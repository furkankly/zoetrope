//! A file's text, however its bytes are stored.
//!
//! An agent may compress a transcript it considers finished: Codex rewrites a
//! rollout untouched for a week as zstd (`.jsonl.zst`), and makes it plain
//! again before it appends to it; `omp gc` moves a session untouched for a
//! month to its archive as gzip (`.jsonl.gz`). That is how the bytes are
//! stored, not what they say, so it is undone here, beneath every provider: a
//! provider only ever sees text. Whether a file is compressed, and how, is
//! read off its first bytes, the format's magic number, never its name, as
//! the provider is.
//!
//! A compressed file is finished: nothing appends to it in that form. The
//! tailer reads one whole, once (`tailer::bytes`).

use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

/// The first four bytes of every zstd frame.
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
/// The first two bytes of every gzip member.
const GZIP_MAGIC: [u8; 2] = [0x1F, 0x8B];

/// How a file's bytes are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coding {
    Plain,
    Zstd,
    Gzip,
}

fn coding(head: &[u8]) -> Coding {
    if head.starts_with(&ZSTD_MAGIC) {
        Coding::Zstd
    } else if head.starts_with(&GZIP_MAGIC) {
        Coding::Gzip
    } else {
        Coding::Plain
    }
}

/// Whether bytes that start a file are compressed: zstd or gzip. No
/// transcript line starts with either: a line is JSON, which starts with
/// printable text.
pub fn is_compressed(head: &[u8]) -> bool {
    coding(head) != Coding::Plain
}

/// A file's bytes as text bytes: decoded when they are compressed, as they
/// are otherwise. Frames or members back to back are one stream, as
/// `zstd -d` and `gunzip` read them.
pub fn decode(bytes: Vec<u8>) -> io::Result<Vec<u8>> {
    match coding(&bytes) {
        Coding::Plain => Ok(bytes),
        Coding::Gzip => {
            let mut out = Vec::new();
            flate2::read::MultiGzDecoder::new(bytes.as_slice()).read_to_end(&mut out)?;
            Ok(out)
        }
        Coding::Zstd => decode_zstd(&bytes),
    }
}

fn decode_zstd(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut input = bytes;
    let mut out = Vec::new();
    while !input.is_empty() {
        let mut frame =
            ruzstd::decoding::StreamingDecoder::new(&mut input).map_err(io::Error::other)?;
        // A frame says how large it decodes to (Codex writes it): room for it
        // at once, rather than doubling up to it. The header is the file's
        // word, so a size past any plausible ratio is not taken.
        let size = frame.decoder.content_size();
        if size <= bytes.len() as u64 * 64 {
            let _ = out.try_reserve(size as usize);
        }
        frame.read_to_end(&mut out)?;
    }
    Ok(out)
}

/// A file's whole text, as bytes.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    decode(std::fs::read(path)?)
}

/// A file's whole text. Not UTF-8 is an error, as for `fs::read_to_string`.
pub fn read_to_string(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// A file's text from its start, decoded only as far as it is read: the
/// first line of a large compressed file costs the first line.
pub fn reader(path: &Path) -> io::Result<Box<dyn BufRead>> {
    let mut file = BufReader::new(std::fs::File::open(path)?);
    match coding(file.fill_buf()?) {
        Coding::Plain => Ok(Box::new(file)),
        Coding::Zstd => {
            let decoder =
                ruzstd::decoding::StreamingDecoder::new(file).map_err(io::Error::other)?;
            Ok(Box::new(BufReader::new(decoder)))
        }
        Coding::Gzip => Ok(Box::new(BufReader::new(
            flate2::bufread::MultiGzDecoder::new(file),
        ))),
    }
}

/// The plain file a compressed one is named after: `x.zst` is `x`, as zstd
/// names what it writes and Codex its rollouts, and `x.gz` is `x`, as gzip
/// does. When that file exists beside the compressed one, it is the newer of
/// the two: the file was made plain again to be written to.
pub fn plain_sibling(path: &Path) -> Option<PathBuf> {
    let ext = path.extension()?;
    (ext == "zst" || ext == "gz").then(|| path.with_extension(""))
}

#[cfg(test)]
pub(crate) fn compress(text: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(text, ruzstd::encoding::CompressionLevel::Fastest)
}

#[cfg(test)]
pub(crate) fn gzip(text: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(text).unwrap();
    e.finish().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &[u8] = b"{\"type\":\"session_meta\"}\n{\"type\":\"event_msg\"}\n";

    #[test]
    fn plain_bytes_pass_through() {
        assert_eq!(decode(TEXT.to_vec()).unwrap(), TEXT);
        assert_eq!(decode(Vec::new()).unwrap(), b"");
    }

    #[test]
    fn compressed_bytes_decode_frame_after_frame() {
        let one = compress(TEXT);
        assert!(is_compressed(&one));
        assert_eq!(decode(one.clone()).unwrap(), TEXT);
        let two = [one.clone(), one].concat();
        assert_eq!(decode(two).unwrap(), [TEXT, TEXT].concat());
    }

    #[test]
    fn gzip_decodes_member_after_member() {
        let one = gzip(TEXT);
        assert!(is_compressed(&one));
        assert_eq!(decode(one.clone()).unwrap(), TEXT);
        let two = [one.clone(), one].concat();
        assert_eq!(decode(two).unwrap(), [TEXT, TEXT].concat());
        let mut broken = gzip(TEXT);
        broken.truncate(12);
        assert!(decode(broken).is_err());
    }

    #[test]
    fn a_reader_decodes_a_gzip_file_from_its_start() {
        let dir = crate::provider::env::scratch("text-reader-gz");
        let path = dir.join("s.jsonl.gz");
        std::fs::write(&path, gzip(TEXT)).unwrap();
        let mut first = String::new();
        reader(&path).unwrap().read_line(&mut first).unwrap();
        assert_eq!(first, "{\"type\":\"session_meta\"}\n");
        assert_eq!(read(&path).unwrap(), TEXT);
        assert_eq!(plain_sibling(&path), Some(dir.join("s.jsonl")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_broken_frame_is_an_error_not_empty_text() {
        let mut broken = compress(TEXT);
        broken.truncate(8);
        assert!(decode(broken).is_err());
    }

    #[test]
    fn a_reader_decodes_a_compressed_file_from_its_start() {
        let dir = crate::provider::env::scratch("text-reader");
        let path = dir.join("rollout.jsonl.zst");
        std::fs::write(&path, compress(TEXT)).unwrap();
        let mut first = String::new();
        reader(&path).unwrap().read_line(&mut first).unwrap();
        assert_eq!(first, "{\"type\":\"session_meta\"}\n");
        assert_eq!(read(&path).unwrap(), TEXT);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_plain_sibling_drops_the_zst() {
        assert_eq!(
            plain_sibling(Path::new("/s/rollout-x.jsonl.zst")),
            Some(PathBuf::from("/s/rollout-x.jsonl"))
        );
        assert_eq!(plain_sibling(Path::new("/s/rollout-x.jsonl")), None);
    }
}
