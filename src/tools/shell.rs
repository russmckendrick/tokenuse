//! Names the programs a call ran, for the Commands ranking.
//!
//! The archive keeps command text as `split_bash_commands` cut it: at every
//! unquoted `;`, `|`, `&&` and `||`, including those inside heredoc bodies.
//! Counting the first word of each piece therefore ranks script lines and
//! keywords next to real commands. This module puts the pieces back together
//! and reads them as shell. It works on what is already stored, so history
//! whose source files are gone is counted correctly too.
use std::collections::HashSet;

use super::ParsedCall;

/// Stands in for the operator removed between two stored pieces.
const CUT: u8 = 0;
/// Substitutions nested deeper than this are skipped, not followed.
const MAX_DEPTH: usize = 40;

/// Every program started by a call's stored commands, in order. Paths are
/// reduced to the file name. Keywords, assignments, script bodies, functions
/// the script defines and names held in variables are left out.
pub fn command_names(pieces: &[String]) -> Vec<String> {
    let text = pieces.join("\0");
    let mut reader = Reader {
        text: &text,
        at: 0,
        names: Vec::new(),
        functions: HashSet::new(),
        heredocs: Vec::new(),
        depth: 0,
        in_backticks: false,
    };
    reader.script(None);
    let Reader {
        mut names,
        functions,
        ..
    } = reader;
    names.retain(|name| !functions.contains(name));
    names
}

/// `command_names` for each call. Agents write long scripts, so a full archive
/// holds over 100 MB of them. Read large sets on several threads.
pub fn command_names_by_call(calls: &[&ParsedCall]) -> Vec<Vec<String>> {
    const PER_THREAD: usize = 4_000;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let size = calls.len().div_ceil(threads).max(PER_THREAD);
    let read = |calls: &[&ParsedCall]| -> Vec<_> {
        calls
            .iter()
            .map(|call| command_names(&call.bash_commands))
            .collect()
    };
    if calls.len() <= size {
        return read(calls);
    }
    std::thread::scope(|scope| {
        let parts: Vec<_> = calls
            .chunks(size)
            .map(|part| scope.spawn(move || read(part)))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().expect("read shell commands"))
            .collect()
    })
}

enum Block {
    Subshell,
    /// Holds whether the next words are a pattern.
    Case(bool),
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    names: Vec<String>,
    functions: HashSet<String>,
    /// Delimiters whose bodies start on the next line.
    heredocs: Vec<String>,
    depth: usize,
    /// A backtick ends the substitution being read instead of opening one.
    in_backticks: bool,
}

impl<'a> Reader<'a> {
    fn peek(&self, ahead: usize) -> Option<u8> {
        self.text.as_bytes().get(self.at + ahead).copied()
    }

    /// Read commands up to `close`, or to the end of the text.
    fn script(&mut self, close: Option<u8>) {
        let mut blocks: Vec<Block> = Vec::new();
        // True where the shell expects a command name.
        let mut start = true;
        // Where the current command's name was recorded.
        let mut current = self.names.len();
        while let Some(byte) = self.peek(0) {
            if start {
                current = self.names.len();
            }
            if Some(byte) == close && (byte != b')' || blocks.is_empty()) {
                self.at += 1;
                return;
            }
            match byte {
                b' ' | b'\t' | b'\r' => self.at += 1,
                b'\\' if self.peek(1) == Some(b'\n') => self.at += 2,
                b'\n' => {
                    self.at += 1;
                    self.skip_heredocs();
                    start = true;
                }
                CUT => {
                    self.at += 1;
                    if !self.heredocs.is_empty() && !self.body_follows() {
                        self.skip_heredocs();
                    }
                    start = true;
                }
                b'#' => self.skip_comment(),
                b';' => {
                    self.at += 1;
                    if matches!(self.peek(0), Some(b';' | b'&')) {
                        self.at += 1;
                        if let Some(Block::Case(pattern)) = blocks.last_mut() {
                            *pattern = true;
                        }
                    }
                    start = true;
                }
                b'&' if self.peek(1) == Some(b'>') => {
                    self.at += 1;
                    self.redirect();
                }
                b'&' | b'|' => {
                    self.at += 1;
                    start = true;
                }
                b'<' | b'>' => self.redirect(),
                b'(' if self.peek(1) == Some(b'(') => {
                    self.skip_balanced(b'(', b')');
                    start = false;
                }
                b'(' => {
                    self.at += 1;
                    if !matches!(blocks.last(), Some(Block::Case(true))) {
                        blocks.push(Block::Subshell);
                        start = true;
                    }
                }
                b')' => {
                    self.at += 1;
                    match blocks.last_mut() {
                        Some(Block::Case(pattern)) => {
                            // The stored text can lose the `;;` before a
                            // pattern, which then reads as a command.
                            if !*pattern {
                                self.names.truncate(current);
                            }
                            *pattern = false;
                            start = true;
                        }
                        Some(Block::Subshell) => {
                            blocks.pop();
                            start = false;
                        }
                        None => start = false,
                    }
                }
                _ => {
                    let word = self.word();
                    if let Some(Block::Case(true)) = blocks.last() {
                        if word == "esac" {
                            blocks.pop();
                            start = false;
                        }
                    } else if start {
                        start = self.command_word(word, &mut blocks);
                    }
                }
            }
        }
    }

    /// Handle a word where a command is expected. Returns whether the shell
    /// still expects one after it.
    fn command_word(&mut self, word: &str, blocks: &mut Vec<Block>) -> bool {
        match word {
            "if" | "then" | "elif" | "else" | "while" | "until" | "do" | "!" | "{" | "time" => {
                return true
            }
            "fi" | "done" | "}" | "for" | "select" | "[" | "break" | "continue" | "return" => {
                return false
            }
            "esac" => {
                if matches!(blocks.last(), Some(Block::Case(_))) {
                    blocks.pop();
                }
                return false;
            }
            "case" => {
                // The subject can hold substitutions, so read it as words.
                while let Some(byte) = self.peek(0) {
                    match byte {
                        b' ' | b'\t' | b'\r' | b'\n' | CUT => self.at += 1,
                        b';' | b'&' | b'|' | b'<' | b'>' | b'(' | b')' => return false,
                        _ => {
                            if self.word() == "in" {
                                blocks.push(Block::Case(true));
                                return false;
                            }
                        }
                    }
                }
                return false;
            }
            "function" => {
                self.skip_blanks();
                let name = self.word().to_owned();
                self.functions.insert(name);
                self.skip_empty_parens();
                return true;
            }
            "[[" => {
                while let Some(byte) = self.peek(0) {
                    if is_break(byte) {
                        self.at += 1;
                    } else if self.word() == "]]" {
                        break;
                    }
                }
                return false;
            }
            _ => {}
        }
        // A file descriptor, as in `2>file`.
        if word.bytes().all(|b| b.is_ascii_digit()) && matches!(self.peek(0), Some(b'<' | b'>')) {
            return true;
        }
        if is_assignment(word) {
            if word.ends_with('=') && self.peek(0) == Some(b'(') {
                self.skip_balanced(b'(', b')');
            }
            return true;
        }
        if self.skip_empty_parens() {
            self.functions.insert(word.to_owned());
            return true;
        }
        if let Some(name) = program(word) {
            self.names.push(name);
        }
        false
    }

    /// The next word with its quotes, following any substitution inside it.
    fn word(&mut self) -> &'a str {
        let text = self.text;
        let from = self.at;
        while let Some(byte) = self.peek(0) {
            match byte {
                _ if is_break(byte) => break,
                b'\\' => self.escape(),
                b'\'' => self.single_quotes(),
                b'"' => self.double_quotes(),
                b'$' => self.dollar(),
                b'`' if self.in_backticks => break,
                b'`' => self.backticks(),
                _ => self.at += 1,
            }
        }
        if self.at == from {
            self.at += 1;
        }
        // Every byte this stops on is ASCII, so the slice is on a boundary.
        text.get(from..self.at).unwrap_or_default()
    }

    fn escape(&mut self) {
        self.at += 1;
        if let Some(next) = self.text[self.at..].chars().next() {
            self.at += next.len_utf8();
        }
    }

    fn single_quotes(&mut self) {
        let rest = &self.text[self.at + 1..];
        self.at += rest.find('\'').map_or(rest.len() + 1, |end| end + 2);
    }

    fn double_quotes(&mut self) {
        self.at += 1;
        while let Some(byte) = self.peek(0) {
            match byte {
                b'"' => {
                    self.at += 1;
                    return;
                }
                b'\\' => self.escape(),
                b'$' => self.dollar(),
                b'`' => self.backticks(),
                _ => self.at += 1,
            }
        }
    }

    fn backticks(&mut self) {
        self.at += 1;
        self.nested(b'`');
    }

    fn dollar(&mut self) {
        self.at += 1;
        match (self.peek(0), self.peek(1)) {
            (Some(b'('), Some(b'(')) => self.skip_balanced(b'(', b')'),
            (Some(b'('), _) => {
                self.at += 1;
                self.nested(b')');
            }
            (Some(b'{'), _) => self.skip_balanced(b'{', b'}'),
            // ANSI-C quotes allow an escaped quote.
            (Some(b'\''), _) => {
                self.at += 1;
                while let Some(byte) = self.peek(0) {
                    match byte {
                        b'\\' => self.escape(),
                        b'\'' => {
                            self.at += 1;
                            return;
                        }
                        _ => self.at += 1,
                    }
                }
            }
            _ => {}
        }
    }

    fn nested(&mut self, close: u8) {
        if self.depth == MAX_DEPTH {
            return;
        }
        self.depth += 1;
        let outer = std::mem::replace(&mut self.in_backticks, close == b'`');
        self.script(Some(close));
        self.in_backticks = outer;
        self.depth -= 1;
    }

    /// Skip arithmetic, an array or a parameter expansion.
    fn skip_balanced(&mut self, open: u8, close: u8) {
        let mut level = 0usize;
        while let Some(byte) = self.peek(0) {
            match byte {
                b'\\' => {
                    self.escape();
                    continue;
                }
                b'\'' if open == b'(' => {
                    self.single_quotes();
                    continue;
                }
                b'"' => {
                    self.double_quotes();
                    continue;
                }
                _ if byte == open => level += 1,
                _ if byte == close => level -= 1,
                _ => {}
            }
            self.at += 1;
            if level == 0 {
                return;
            }
        }
    }

    fn skip_blanks(&mut self) {
        while matches!(self.peek(0), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    /// The `()` of a function definition.
    fn skip_empty_parens(&mut self) -> bool {
        let from = self.at;
        self.skip_blanks();
        if self.peek(0) == Some(b'(') {
            self.at += 1;
            self.skip_blanks();
            if self.peek(0) == Some(b')') {
                self.at += 1;
                return true;
            }
        }
        self.at = from;
        false
    }

    /// A comment runs to the end of its line, across any operators that were
    /// cut from it. Text stored without line breaks can only end at a cut.
    fn skip_comment(&mut self) {
        let rest = &self.text.as_bytes()[self.at..];
        let line = rest.iter().position(|b| *b == b'\n');
        let end = line.or_else(|| rest.iter().position(|b| *b == CUT));
        self.at += end.unwrap_or(rest.len());
    }

    fn redirect(&mut self) {
        let first = self.peek(0);
        self.at += 1;
        match (first, self.peek(0)) {
            (_, Some(b'(')) => {
                self.at += 1;
                self.nested(b')');
                return;
            }
            (Some(b'<'), Some(b'<')) if self.peek(1) == Some(b'<') => self.at += 2,
            (Some(b'<'), Some(b'<')) => {
                self.at += 1;
                if self.peek(0) == Some(b'-') {
                    self.at += 1;
                }
                self.skip_blanks();
                if self.peek(0).is_some_and(|byte| !is_break(byte)) {
                    let delimiter = unquote(self.word());
                    self.heredocs.push(delimiter);
                }
                return;
            }
            (_, Some(b'<' | b'>' | b'&' | b'|')) => self.at += 1,
            _ => {}
        }
        self.skip_blanks();
        if self.peek(0).is_some_and(|byte| !is_break(byte)) {
            self.word();
        }
    }

    /// At a cut on the line that opened a heredoc: whether the body is still
    /// to come after a line break. Otherwise the line breaks were cut too.
    fn body_follows(&self) -> bool {
        let rest = &self.text[self.at..];
        let Some(line) = rest.find('\n') else {
            return false;
        };
        let delimiter = self.heredocs[0].as_str();
        !rest[..line]
            .split('\0')
            .any(|part| part.trim() == delimiter)
    }

    fn skip_heredocs(&mut self) {
        for delimiter in std::mem::take(&mut self.heredocs) {
            loop {
                let rest = &self.text[self.at..];
                if rest.is_empty() {
                    return;
                }
                let end = rest.find(['\n', '\0']).unwrap_or(rest.len());
                self.at += end;
                if rest[..end].trim() == delimiter {
                    break;
                }
                self.at = (self.at + 1).min(self.text.len());
            }
        }
    }
}

fn is_break(byte: u8) -> bool {
    matches!(
        byte,
        b' ' | b'\t' | b'\r' | b'\n' | CUT | b';' | b'&' | b'|' | b'<' | b'>' | b'(' | b')'
    )
}

fn unquote(word: &str) -> String {
    word.replace(['\'', '"', '\\'], "")
}

/// `NAME=value`, `NAME+=value` or `NAME[index]=value`.
fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let name = name.strip_suffix('+').unwrap_or(name);
    let name = name.split('[').next().unwrap_or(name);
    !name.starts_with(|c: char| c.is_ascii_digit())
        && !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The file name of a program, or `None` for anything that cannot be one.
fn program(word: &str) -> Option<String> {
    let word = unquote(word);
    let name = word.rsplit('/').next()?;
    let valid = name.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.'))
        && name.chars().any(char::is_alphabetic)
        && name
            .chars()
            // Apps are run by quoted path, and their names can hold spaces.
            .all(|c| {
                c.is_alphanumeric()
                    || matches!(c, '_' | '-' | '.' | '+' | '@')
                    || (c == ' ' && word.contains('/'))
            });
    valid.then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::jsonl::split_bash_commands;

    /// Names after the round trip through the stored form.
    fn names(script: &str) -> Vec<String> {
        command_names(&split_bash_commands(script))
    }

    #[test]
    fn pipelines_lists_and_lines_name_each_program() {
        assert_eq!(
            names("cargo test 2>&1 | tail -5 && git status; ls\nrg foo src || echo none &\nwait"),
            ["cargo", "tail", "git", "ls", "rg", "echo", "wait"]
        );
        assert_eq!(names("make \\\n  --jobs 4\npwd"), ["make", "pwd"]);
        assert_eq!(names("ls &> out.txt; 2>/dev/null cat x"), ["ls", "cat"]);
    }

    #[test]
    fn loops_and_conditions_count_only_their_commands() {
        assert_eq!(
            names("for f in *.rs; do wc -l \"$f\"; done | sort -n"),
            ["wc", "sort"]
        );
        assert_eq!(
            names("if [ -f a ] && ! grep -q x a; then\n  rm a\nelse\n  touch a\nfi"),
            ["grep", "rm", "touch"]
        );
        assert_eq!(
            names("while read -r l; do echo $l; [[ $l == a || $l < b ]] && break; done < f"),
            ["read", "echo"]
        );
        assert_eq!(names("for ((i=0;i<3;i++)); do sleep 1; done"), ["sleep"]);
    }

    #[test]
    fn case_patterns_are_not_commands() {
        assert_eq!(
            names("case \"$1\" in\n  start) npm start ;;\n  stop)\n    pkill node\n    ;;\n  *) exit 1 ;;\nesac\ngit status"),
            ["npm", "pkill", "exit", "git"]
        );
    }

    #[test]
    fn functions_are_followed_but_not_ranked() {
        assert_eq!(
            names("shot() {\n  curl -s $1 | jq .\n}\nfunction tidy { rm -f x; }\nshot a; shot b; tidy"),
            ["curl", "jq", "rm"]
        );
    }

    #[test]
    fn heredoc_bodies_are_not_commands() {
        let script = "python3 - <<'EOF'\nimport re\ns = open(p).read(); t = s | x\nif s:\n    print(\"don't\");\nEOF\ncargo fmt";
        assert_eq!(names(script), ["python3", "cargo"]);
        // An operator after the marker still belongs to the opening line.
        assert_eq!(
            names("cat <<EOF | sort && wc -l x\nb; }\na\nEOF\nls"),
            ["cat", "sort", "wc", "ls"]
        );
        assert_eq!(
            names("cat > a.js <<-\"A\" ; cat > b.js <<B\nconst a = 1;\n\tA\nlet b;\nB\nnode a.js"),
            ["cat", "cat", "node"]
        );
        assert_eq!(names("cat <<< \"a; b\" | wc -c"), ["cat", "wc"]);
        // A body with no end marker runs to the end of the script.
        assert_eq!(names("cat <<EOF\nconst a = 1;\n}"), ["cat"]);
    }

    #[test]
    fn commands_stored_without_line_breaks_are_understood() {
        let flat = "cat > a <<EOF\nconst a = 1\n}\nEOF\n# a note\nnode a".replace('\n', ";");
        assert_eq!(command_names(&split_bash_commands(&flat)), ["cat", "node"]);
    }

    #[test]
    fn substitutions_quotes_and_assignments_are_read() {
        assert_eq!(
            names("V=$(git describe | head -1) FOO=\"a; b\" cargo run"),
            ["git", "head", "cargo"]
        );
        assert_eq!(
            names("git commit -m \"$(cat <<'EOF'\nFix (it); don't | break\nEOF\n)\" && git push"),
            ["git", "cat", "git"]
        );
        assert_eq!(
            names("echo `date`; x=`git log -1 | head`; list=(a b c); echo ${x:-};"),
            ["echo", "date", "git", "head", "echo"]
        );
        assert_eq!(
            names("diff <(sort a) <(sort b); (cd x && ls)"),
            ["diff", "sort", "sort", "cd", "ls"]
        );
        assert_eq!(
            names("echo done; echo '}' # rm x; ls\npwd"),
            ["echo", "echo", "pwd"]
        );
        assert_eq!(names("n=$(( (1 + 2) * 3 )); true"), ["true"]);
    }

    #[test]
    fn paths_become_file_names_and_unknown_programs_are_left_out() {
        assert_eq!(
            names("/usr/bin/env ls; ./scripts/build.sh; $BIN --help; \"$DIR/run.sh\" a"),
            ["env", "build.sh", "run.sh"]
        );
        assert_eq!(
            names("'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' --headless"),
            ["Google Chrome"]
        );
        assert_eq!(names("} ; ) ; 42 ; ** ; -x"), Vec::<String>::new());
    }

    #[test]
    fn damaged_scripts_never_panic() {
        let parts = [
            "\"", "'", "`", "$(", "${", "((", "<<", "<<E", "\\", "case", " in ", "esac", ")", "{",
            "é", "\n", ";", "[[", "$'", "function", "=", "(", "\0",
        ];
        for a in parts {
            for b in parts {
                for c in parts {
                    command_names(&[format!("{a}{b}"), c.to_owned(), format!("{c}{a}")]);
                }
            }
        }
        command_names(&["$(".repeat(50_000)]);
        command_names(&["\"$(`".repeat(20_000)]);
    }

    #[test]
    fn large_sets_keep_their_order() {
        let calls: Vec<_> = (0..9_001)
            .map(|i| ParsedCall {
                bash_commands: vec![format!("tool{i} run")],
                ..Default::default()
            })
            .collect();
        let names = command_names_by_call(&calls.iter().collect::<Vec<_>>());
        assert_eq!(names.len(), calls.len());
        assert_eq!(names[0], ["tool0"]);
        assert_eq!(names[9_000], ["tool9000"]);
    }
}
