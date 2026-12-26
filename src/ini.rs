//! INI files edited line by line, so that comments, order, repeated and
//! unknown keys survive.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ini {
    lines: Vec<String>,
    crlf: bool,
}

fn header(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']').map(str::trim)
}

fn pair(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.trim()))
}

/// Decode a file as ARK writes them: UTF-8, or UTF-16 when it has text outside
/// ASCII.
pub fn decode(raw: &[u8]) -> Option<String> {
    let wide = |bytes: &[u8], from: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.as_chunks().0.iter().map(|pair| from(*pair)).collect();
        String::from_utf16(&units).ok()
    };
    match raw {
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        _ => String::from_utf8(raw.to_vec()).ok(),
    }
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        let text = text.trim_start_matches('\u{feff}');
        Self { lines: text.lines().map(str::to_owned).collect(), crlf: text.contains("\r\n") }
    }

    pub fn render(&self) -> String {
        let end = if self.crlf { "\r\n" } else { "\n" };
        self.lines.iter().flat_map(|line| [line.as_str(), end]).collect()
    }

    /// Indices of the lines that belong to a section, which may be split.
    fn body<'a>(&'a self, section: &'a str) -> impl Iterator<Item = usize> + 'a {
        let mut inside = false;
        self.lines.iter().enumerate().filter_map(move |(index, line)| {
            if let Some(name) = header(line) {
                inside = name.eq_ignore_ascii_case(section);
                return None;
            }
            inside.then_some(index)
        })
    }

    fn matches<'a>(&'a self, section: &'a str, key: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.body(section)
            .filter(move |&index| pair(&self.lines[index]).is_some_and(|(name, _)| name.eq_ignore_ascii_case(key)))
    }

    /// Section, key and value of every line that has them.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        let mut section = "";
        self.lines.iter().filter_map(move |line| {
            if let Some(name) = header(line) {
                section = name;
            }
            pair(line).map(|(key, value)| (section, key, value))
        })
    }

    /// The value of a key. The last one wins, as in the game.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.matches(section, key).last().and_then(|index| pair(&self.lines[index])).map(|(_, value)| value)
    }

    /// Every value of a key that is a list, in order.
    pub fn all(&self, section: &str, key: &str) -> Vec<&str> {
        self.matches(section, key).filter_map(|index| pair(&self.lines[index])).map(|(_, value)| value).collect()
    }

    /// Change a whole list, leaving it where it was.
    pub fn set_all(&mut self, section: &str, key: &str, values: &[String]) {
        if self.all(section, key) == values {
            return;
        }
        let place = self.matches(section, key).next();
        let Some((first, rest)) = values.split_first() else { return self.remove(section, key) };
        let at = match place {
            Some(at) => {
                self.remove(section, key);
                at
            }
            None => {
                self.set(section, key, "");
                let at = self.matches(section, key).next().unwrap_or_default();
                self.lines.remove(at);
                at
            }
        };
        let line = |value: &String| format!("{key}={}", value.replace(char::is_control, ""));
        self.lines.splice(at..at, std::iter::once(first).chain(rest).map(line));
    }

    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        // A line break would let a value add keys of its own.
        let value: String = value.chars().filter(|c| !c.is_control()).collect();
        let line = format!("{key}={value}");
        if let Some(index) = self.matches(section, key).last() {
            self.lines[index] = line;
            return;
        }
        let start =
            self.lines.iter().rposition(|line| header(line).is_some_and(|name| name.eq_ignore_ascii_case(section)));
        match start {
            Some(start) => {
                let end = self.lines[start + 1..]
                    .iter()
                    .position(|line| header(line).is_some())
                    .map_or(self.lines.len(), |offset| start + 1 + offset);
                // After the last line with text, before the blank ones.
                let at =
                    (start + 1..end).rev().find(|&i| !self.lines[i].trim().is_empty()).map_or(start + 1, |i| i + 1);
                self.lines.insert(at, line);
            }
            None => {
                if self.lines.last().is_some_and(|line| !line.trim().is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.extend([format!("[{section}]"), line]);
            }
        }
    }

    /// Replace every value of a key, for showing the file without secrets.
    pub fn mask(&mut self, section: &str, key: &str, mask: &str) {
        let found: Vec<usize> = self.matches(section, key).collect();
        for index in found {
            self.lines[index] = format!("{key}={mask}");
        }
    }

    pub fn remove(&mut self, section: &str, key: &str) {
        let doomed: Vec<usize> = self.matches(section, key).collect();
        for index in doomed.into_iter().rev() {
            self.lines.remove(index);
        }
    }

    /// Set or remove, depending on whether there is a value.
    pub fn put(&mut self, section: &str, key: &str, value: Option<&str>) {
        match value {
            Some(value) => self.set(section, key, value),
            None => self.remove(section, key),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "; mine\n[ServerSettings]\nXPMultiplier=1.0\n# note\nWeirdKey=keep\n\n[Other]\nA=1\n";

    #[test]
    fn untouched_files_do_not_change() {
        assert_eq!(Ini::parse(SAMPLE).render(), SAMPLE);
        let windows = SAMPLE.replace('\n', "\r\n");
        assert_eq!(Ini::parse(&windows).render(), windows);
    }

    #[test]
    fn edits_touch_one_line() {
        let mut ini = Ini::parse(SAMPLE);
        ini.set("serversettings", "xpmultiplier", "3");
        ini.set("ServerSettings", "New", "x");
        ini.set("Brand", "K", "v");
        assert_eq!(
            ini.render(),
            "; mine\n[ServerSettings]\nxpmultiplier=3\n# note\nWeirdKey=keep\nNew=x\n\n[Other]\nA=1\n\n[Brand]\nK=v\n"
        );
        ini.remove("Other", "a");
        assert_eq!(ini.get("Other", "A"), None);
    }

    #[test]
    fn repeated_keys_and_sections() {
        let mut ini = Ini::parse("[S]\nItem=1\nItem=2\n[T]\nItem=9\n[S]\nItem=3\n");
        assert_eq!(ini.get("S", "Item"), Some("3"));
        ini.set("S", "Item", "4");
        assert_eq!(ini.render(), "[S]\nItem=1\nItem=2\n[T]\nItem=9\n[S]\nItem=4\n");
        ini.remove("S", "Item");
        assert_eq!(ini.render(), "[S]\n[T]\nItem=9\n[S]\n");
    }

    #[test]
    fn whole_lists_change_in_their_place() {
        let list = |values: &[&str]| values.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>();
        let mut ini = Ini::parse("[S]\nA=1\nItem=1\nitem=2\nB=2\n\n[T]\nC=3\n");
        assert_eq!(ini.all("S", "Item"), ["1", "2"]);
        ini.set_all("S", "Item", &list(&["7", "8", "9\nX=1"]));
        assert_eq!(ini.render(), "[S]\nA=1\nItem=7\nItem=8\nItem=9X=1\nB=2\n\n[T]\nC=3\n");
        ini.set_all("S", "Item", &[]);
        ini.set_all("S", "New", &list(&["a", "b"]));
        assert_eq!(ini.render(), "[S]\nA=1\nB=2\nNew=a\nNew=b\n\n[T]\nC=3\n");
        ini.set_all("U", "New", &list(&["a"]));
        assert_eq!(ini.all("U", "New"), ["a"]);
    }

    #[test]
    fn values_cannot_inject_lines() {
        let mut ini = Ini::default();
        ini.set("S", "Name", "a\n[ServerSettings]\r\nServerAdminPassword=x");
        assert_eq!(ini.render().lines().count(), 2);
    }

    #[test]
    fn decodes_utf16() {
        let raw: Vec<u8> = [0xff, 0xfe].into_iter().chain("ñ=1".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&raw).as_deref(), Some("ñ=1"));
        assert_eq!(decode("\u{feff}ñ".as_bytes()).as_deref(), Some("ñ"));
        assert_eq!(decode(&[0xc3, 0x28]), None);
    }
}
