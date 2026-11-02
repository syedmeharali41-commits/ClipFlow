pub fn decode_unicode(bytes: &[u8]) -> Result<String, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err("Invalid Unicode clipboard allocation".into());
    }
    let wide: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| u16::from_le_bytes([v[0], v[1]]))
        .collect();
    let end = wide
        .iter()
        .position(|&v| v == 0)
        .ok_or("Unterminated Unicode clipboard data")?;
    String::from_utf16(&wide[..end]).map_err(|e| e.to_string())
}
pub fn decode_dropfiles(bytes: &[u8]) -> Result<Vec<String>, String> {
    if bytes.len() < 20 {
        return Err("Truncated file list".into());
    }
    let offset = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
    if offset < 20 || offset >= bytes.len() {
        return Err("Invalid file-list offset".into());
    }
    if bytes[16..20] == [0, 0, 0, 0] {
        return Err("Legacy ANSI file list requires native conversion".into());
    }
    let data = &bytes[offset..];
    if !data.len().is_multiple_of(2) {
        return Err("Malformed file list".into());
    }
    let wide: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| u16::from_le_bytes([v[0], v[1]]))
        .collect();
    if !wide.windows(2).any(|v| v == [0, 0]) {
        return Err("Unterminated file list".into());
    }
    let mut result = Vec::new();
    for name in wide.split(|v| *v == 0) {
        if name.is_empty() {
            break;
        }
        result.push(String::from_utf16(name).map_err(|e| e.to_string())?);
    }
    Ok(result)
}
pub fn encode_dropfiles(paths: &[String]) -> Vec<u8> {
    let mut data = vec![0u8; 20];
    data[0..4].copy_from_slice(&20u32.to_le_bytes());
    data[16..20].copy_from_slice(&1u32.to_le_bytes());
    for path in paths {
        for unit in path.encode_utf16().chain(std::iter::once(0)) {
            data.extend_from_slice(&unit.to_le_bytes());
        }
    }
    data.extend_from_slice(&0u16.to_le_bytes());
    data
}
pub fn html_fragment(data: &[u8]) -> Result<String, String> {
    let header = String::from_utf8_lossy(&data[..data.len().min(4096)]);
    let offset = |key: &str| -> Option<usize> {
        header.lines().find_map(|line| {
            line.strip_prefix(key)
                .and_then(|v| v.trim().parse::<usize>().ok())
        })
    };
    let start = offset("StartFragment:").ok_or("HTML has no fragment offset")?;
    let end = offset("EndFragment:").ok_or("HTML has no fragment end")?;
    if end < start || end > data.len() {
        return Err("HTML clipboard offsets exceed allocation".into());
    }
    String::from_utf8(data[start..end].to_vec()).map_err(|e| e.to_string())
}
pub fn html_document(data: &[u8]) -> Result<String, String> {
    let header = String::from_utf8_lossy(&data[..data.len().min(4096)]);
    let offset = |key: &str| -> Option<usize> {
        header.lines().find_map(|line| {
            line.strip_prefix(key)
                .and_then(|v| v.trim().parse::<usize>().ok())
        })
    };
    if let (Some(start), Some(end)) = (offset("StartHTML:"), offset("EndHTML:")) {
        if end < start || end > data.len() {
            return Err("HTML document offsets exceed allocation".into());
        }
        // Validate the selected fragment as well, before keeping the full formatting context.
        html_fragment(data)?;
        return String::from_utf8(data[start..end].to_vec()).map_err(|e| e.to_string());
    }
    html_fragment(data)
}
pub fn encode_html(fragment: &str) -> Vec<u8> {
    const START: &str = "<!--StartFragment-->";
    const END: &str = "<!--EndFragment-->";
    let (document, fragment_start, fragment_end) =
        if let (Some(start), Some(end)) = (fragment.find(START), fragment.find(END)) {
            if end >= start + START.len() {
                (fragment.to_owned(), start + START.len(), end)
            } else {
                wrapped_fragment(fragment)
            }
        } else {
            wrapped_fragment(fragment)
        };
    let header = |a, b, c, d| {
        format!("Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n")
    };
    let start = header(0, 0, 0, 0).len();
    let mut value = header(
        start,
        start + document.len(),
        start + fragment_start,
        start + fragment_end,
    )
    .into_bytes();
    value.extend_from_slice(document.as_bytes());
    value.push(0);
    value
}
fn wrapped_fragment(fragment: &str) -> (String, usize, usize) {
    let prefix = "<html><body><!--StartFragment-->";
    let suffix = "<!--EndFragment--></body></html>";
    (
        format!("{prefix}{fragment}{suffix}"),
        prefix.len(),
        prefix.len() + fragment.len(),
    )
}
pub fn dib_to_bmp(dib: &[u8], max: usize) -> Result<Vec<u8>, String> {
    if dib.len() < 40 || dib.len() > max {
        return Err("DIB size is outside capture limit".into());
    }
    let read = |i| u32::from_le_bytes(dib[i..i + 4].try_into().unwrap());
    let header = read(0) as usize;
    let width = read(4) as i32;
    let height = read(8) as i32;
    let bpp = u16::from_le_bytes(dib[14..16].try_into().unwrap());
    if !(40..=124).contains(&header)
        || header > dib.len()
        || width <= 0
        || height == 0
        || height == i32::MIN
        || ![1, 4, 8, 16, 24, 32].contains(&bpp)
    {
        return Err("Invalid DIB header".into());
    }
    let pixels = (width as u64)
        .checked_mul(height.unsigned_abs() as u64)
        .and_then(|v| v.checked_mul(4))
        .ok_or("Image dimension overflow")?;
    if pixels > max as u64 {
        return Err("Decoded image exceeds capture limit".into());
    }
    let palette = if read(32) > 0 {
        read(32) as usize * 4
    } else if bpp <= 8 {
        (1usize << bpp) * 4
    } else if read(16) == 3 && header == 40 {
        12
    } else {
        0
    };
    let offset = header.checked_add(palette).ok_or("DIB offset overflow")?;
    if offset >= dib.len() {
        return Err("DIB has no pixel data".into());
    }
    let mut bmp = Vec::with_capacity(dib.len() + 14);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((dib.len() + 14) as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&((offset + 14) as u32).to_le_bytes());
    bmp.extend_from_slice(dib);
    Ok(bmp)
}

#[derive(Debug, PartialEq, Eq)]
pub enum CopyFormat {
    Unicode,
    Html,
    Rtf,
    Files,
}
pub struct CopyContent<'a> {
    pub text: Option<&'a str>,
    pub html: Option<&'a str>,
    pub rtf: Option<&'a str>,
    pub files: &'a [String],
}
pub fn copy_formats(
    input: CopyContent<'_>,
    expanded: Option<&str>,
    plain: bool,
) -> Result<Vec<(CopyFormat, Vec<u8>)>, String> {
    if input.files.iter().any(|path| path.contains('\0')) {
        return Err("File paths cannot contain NUL characters".into());
    }
    let fallback = if !input.files.is_empty() {
        Some(input.files.join("\n"))
    } else if let Some(html) = input.html {
        Some(html_plain(html))
    } else {
        input.rtf.and_then(rtf_plain)
    };
    let text = expanded
        .or(input.text.filter(|v| !v.is_empty()))
        .or(fallback.as_deref());
    let mut result = Vec::new();
    if let Some(text) = text {
        result.push((
            CopyFormat::Unicode,
            text.encode_utf16()
                .chain(Some(0))
                .flat_map(u16::to_le_bytes)
                .collect(),
        ));
    }
    if !plain && expanded.is_none() {
        if let Some(html) = input.html {
            result.push((CopyFormat::Html, encode_html(html)));
        }
        if let Some(rtf) = input.rtf {
            let mut bytes = rtf
                .chars()
                .map(|v| u8::try_from(v as u32))
                .collect::<Result<Vec<_>, _>>()
                .unwrap_or_else(|_| rtf.as_bytes().to_vec());
            bytes.push(0);
            result.push((CopyFormat::Rtf, bytes));
        }
        if !input.files.is_empty() {
            result.push((CopyFormat::Files, encode_dropfiles(input.files)));
        }
    }
    if result.is_empty() {
        return Err("This clip has no supported clipboard representation".into());
    }
    Ok(result)
}
fn html_plain(html: &str) -> String {
    let mut output = String::new();
    let mut index = 0;
    let mut hidden = 0usize;
    while index < html.len() {
        let rest = &html[index..];
        if rest.starts_with('<') {
            if let Some(end) = rest.find('>') {
                let tag = rest[1..end].trim().to_ascii_lowercase();
                let closing = tag.starts_with('/');
                let name = tag
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                if ["head", "script", "style"].contains(&name) {
                    if closing {
                        hidden = hidden.saturating_sub(1);
                    } else {
                        hidden += 1;
                    }
                }
                if hidden == 0
                    && (["br", "br/"].contains(&name)
                        || (closing && ["p", "div", "li", "tr"].contains(&name)))
                {
                    output.push('\n');
                }
                index += end + 1;
                continue;
            }
        }
        let ch = rest.chars().next().unwrap();
        if hidden == 0 {
            if ch == '&' {
                if let Some(end) = rest.find(';').filter(|end| *end < 16) {
                    let entity = &rest[1..end];
                    let decoded = match entity {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" | "#39" => Some('\''),
                        "nbsp" => Some(' '),
                        _ => entity
                            .strip_prefix("#x")
                            .or_else(|| entity.strip_prefix("#X"))
                            .and_then(|v| u32::from_str_radix(v, 16).ok())
                            .or_else(|| entity.strip_prefix('#').and_then(|v| v.parse().ok()))
                            .and_then(char::from_u32),
                    };
                    if let Some(decoded) = decoded {
                        output.push(decoded);
                        index += end + 1;
                        continue;
                    }
                }
            }
            output.push(ch);
        }
        index += ch.len_utf8();
    }
    output
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
fn rtf_plain(rtf: &str) -> Option<String> {
    if !rtf.trim_start().starts_with("{\\rtf") {
        return None;
    }
    let chars: Vec<char> = rtf.chars().collect();
    let mut result = Vec::<u16>::new();
    let mut groups = Vec::new();
    let mut hidden = false;
    let mut unicode_skip = 1usize;
    let mut fallback = 0usize;
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        index += 1;
        match ch {
            '{' => groups.push((hidden, unicode_skip)),
            '}' => {
                if let Some(state) = groups.pop() {
                    (hidden, unicode_skip) = state;
                }
            }
            '\\' => {
                let Some(&next) = chars.get(index) else {
                    break;
                };
                index += 1;
                if next == '*' {
                    hidden = true;
                    continue;
                }
                if next == '\'' {
                    if index + 2 <= chars.len() {
                        let hex: String = chars[index..index + 2].iter().collect();
                        index += 2;
                        if fallback > 0 {
                            fallback -= 1;
                        } else if !hidden {
                            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                                let ch = windows_1252(byte);
                                result.extend(ch.encode_utf16(&mut [0; 2]).iter().copied());
                            }
                        }
                    }
                    continue;
                }
                if !next.is_ascii_alphabetic() {
                    if !hidden {
                        let symbol = match next {
                            '~' => Some(' '),
                            '_' => Some('-'),
                            '\\' | '{' | '}' => Some(next),
                            _ => None,
                        };
                        if let Some(ch) = symbol {
                            if fallback > 0 {
                                fallback -= 1;
                            } else {
                                result.extend(ch.encode_utf16(&mut [0; 2]).iter().copied());
                            }
                        }
                    }
                    continue;
                }
                let start = index - 1;
                while chars.get(index).is_some_and(char::is_ascii_alphabetic) {
                    index += 1;
                }
                let word: String = chars[start..index].iter().collect();
                let number_start = index;
                if chars.get(index) == Some(&'-') {
                    index += 1;
                }
                while chars.get(index).is_some_and(char::is_ascii_digit) {
                    index += 1;
                }
                let number = chars[number_start..index]
                    .iter()
                    .collect::<String>()
                    .parse::<i32>()
                    .ok();
                if chars.get(index) == Some(&' ') {
                    index += 1;
                }
                if [
                    "fonttbl",
                    "colortbl",
                    "stylesheet",
                    "info",
                    "pict",
                    "object",
                    "header",
                    "footer",
                ]
                .contains(&word.as_str())
                {
                    hidden = true;
                    continue;
                }
                if word == "uc" {
                    unicode_skip = number.unwrap_or(1).clamp(0, 16) as usize;
                    continue;
                }
                if word == "bin" {
                    index = index
                        .saturating_add(number.unwrap_or(0).max(0) as usize)
                        .min(chars.len());
                    continue;
                }
                if hidden {
                    continue;
                }
                match word.as_str() {
                    "u" => {
                        if let Some(unit) = number {
                            result.push(unit as u16);
                            fallback = unicode_skip;
                        }
                    }
                    "par" | "line" => result.push(10),
                    "tab" => result.push(9),
                    _ => {}
                }
            }
            '\r' | '\n' => {}
            _ => {
                if fallback > 0 {
                    fallback -= 1;
                } else if !hidden {
                    result.extend(ch.encode_utf16(&mut [0; 2]).iter().copied());
                }
            }
        }
    }
    Some(String::from_utf16_lossy(&result).trim().to_owned())
}
fn windows_1252(byte: u8) -> char {
    const SPECIAL: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    if (0x80..=0x9f).contains(&byte) {
        SPECIAL[(byte - 0x80) as usize]
    } else {
        char::from(byte)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_copy_accepts_html_without_unicode_text() {
        let formats = copy_formats(
            CopyContent {
                text: None,
                html: Some("<b>Hello &amp; café</b>"),
                rtf: None,
                files: &[],
            },
            None,
            false,
        )
        .unwrap();
        assert!(formats.iter().any(|(kind, _)| *kind == CopyFormat::Html));
        let unicode = &formats
            .iter()
            .find(|(kind, _)| *kind == CopyFormat::Unicode)
            .unwrap()
            .1;
        assert_eq!(decode_unicode(unicode).unwrap(), "Hello & café");
    }
    #[test]
    fn original_copy_accepts_rtf_without_unicode_text() {
        let rtf = r"{\rtf1\ansi Hello \b café\b0\par Next}";
        let formats = copy_formats(
            CopyContent {
                text: None,
                html: None,
                rtf: Some(rtf),
                files: &[],
            },
            None,
            false,
        )
        .unwrap();
        assert!(formats.iter().any(|(kind, _)| *kind == CopyFormat::Rtf));
        assert_eq!(
            decode_unicode(
                &formats
                    .iter()
                    .find(|(kind, _)| *kind == CopyFormat::Unicode)
                    .unwrap()
                    .1
            )
            .unwrap(),
            "Hello café\nNext"
        );
    }
    #[test]
    fn imported_files_can_copy_original_and_plain_without_content_text() {
        let files = vec!["C:\\a.txt".into(), "C:\\b.txt".into()];
        let formats = copy_formats(
            CopyContent {
                text: None,
                html: None,
                rtf: None,
                files: &files,
            },
            None,
            false,
        )
        .unwrap();
        assert_eq!(
            decode_dropfiles(
                &formats
                    .iter()
                    .find(|(kind, _)| *kind == CopyFormat::Files)
                    .unwrap()
                    .1
            )
            .unwrap(),
            files
        );
        let plain = copy_formats(
            CopyContent {
                text: None,
                html: None,
                rtf: None,
                files: &files,
            },
            None,
            true,
        )
        .unwrap();
        assert_eq!(plain.len(), 1);
        assert_eq!(decode_unicode(&plain[0].1).unwrap(), "C:\\a.txt\nC:\\b.txt");
    }
    #[test]
    fn utf16_read_requires_terminator_inside_allocation() {
        assert_eq!(decode_unicode(&[65, 0, 0, 0]).unwrap(), "A");
        assert!(decode_unicode(&[65, 0]).is_err());
        assert!(decode_unicode(&[65]).is_err());
    }
    #[test]
    fn dropfiles_rejects_out_of_bounds_and_preserves_multiple_paths() {
        assert!(decode_dropfiles(&[0; 10]).is_err());
        let mut bytes = vec![0; 20];
        bytes[0..4].copy_from_slice(&20u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&1u32.to_le_bytes());
        bytes.extend(
            "C:\\a.txt\0C:\\b.txt\0\0"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        assert_eq!(
            decode_dropfiles(&bytes).unwrap(),
            vec!["C:\\a.txt", "C:\\b.txt"]
        );
        bytes[0..4].copy_from_slice(&999u32.to_le_bytes());
        assert!(decode_dropfiles(&bytes).is_err());
    }
    #[test]
    fn html_offsets_are_byte_offsets_and_fragment_roundtrips() {
        let body = "<b>café 🦊</b>";
        assert_eq!(html_fragment(&encode_html(body)).unwrap(), body);
        assert!(html_fragment(b"StartFragment:999999\r\nEndFragment:999999\r\n").is_err());
    }
    #[test]
    fn rich_document_retains_context_and_fragment_boundaries() {
        let document="<html><head><style>b{color:red}</style></head><body><!--StartFragment--><b>x</b><!--EndFragment--></body></html>";
        assert_eq!(html_fragment(&encode_html(document)).unwrap(), "<b>x</b>");
        assert_eq!(html_document(&encode_html(document)).unwrap(), document);
    }
    #[test]
    fn malformed_dib_never_allocates_unbounded_image() {
        assert!(dib_to_bmp(&[0; 40], 1024).is_err());
        let mut dib = vec![0; 40];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&i32::MAX.to_le_bytes());
        dib[8..12].copy_from_slice(&i32::MAX.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        assert!(dib_to_bmp(&dib, 20_000_000).is_err());
    }
}
