//! A file's text, however its bytes are stored.
//!
//! An agent may compress a transcript it considers finished: Codex rewrites a
//! rollout untouched for a week as zstd (`.jsonl.zst`), and makes it plain
//! again before it appends to it. That is how the bytes are stored, not what
//! they say, so it is undone here, beneath every provider: a provider only
//! ever sees text. Whether a file is compressed is read off its first bytes,
//! the zstd magic number, never its name, as the provider is.
//!
//! A compressed file is finished: nothing appends to it in that form. The
//! tailer reads one whole, once (`tailer::bytes`).

use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

/// The first four bytes of every zstd frame.
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// Whether bytes that start a file are zstd.
pub fn is_compressed(head: &[u8]) -> bool {
    head.starts_with(&ZSTD_MAGIC)
}

/// A file's bytes as text bytes: decoded when they are compressed, as they
/// are otherwise. Frames back to back are one stream, as `zstd -d` reads them.
pub fn decode(bytes: Vec<u8>) -> io::Result<Vec<u8>> {
    if !is_compressed(&bytes) {
        return Ok(bytes);
    }
    let mut input = bytes.as_slice();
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
    if is_compressed(file.fill_buf()?) {
        let decoder = ruzstd::decoding::StreamingDecoder::new(file).map_err(io::Error::other)?;
        return Ok(Box::new(BufReader::new(decoder)));
    }
    Ok(Box::new(file))
}

/// The plain file a compressed one is named after: `x.zst` is `x`, as zstd
/// names what it writes and Codex its rollouts. When that file exists beside
/// the compressed one, it is the newer of the two: the file was made plain
/// again to be written to.
pub fn plain_sibling(path: &Path) -> Option<PathBuf> {
    (path.extension()? == "zst").then(|| path.with_extension(""))
}

#[cfg(test)]
pub(crate) fn compress(text: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(text, ruzstd::encoding::CompressionLevel::Fastest)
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
