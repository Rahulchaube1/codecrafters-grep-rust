/// Zero-dependency ERE regex engine supporting character classes, anchors,
/// quantifiers (`+`, `?`, `*`, `{n,m}`), alternation, nested capturing groups, and backreferences.

#[derive(Debug, Clone)]
pub enum ClassItem {
    Single(char),
    Range(char, char),
    Digit,
    Word,
}

impl ClassItem {
    fn matches(&self, c: char) -> bool {
        match *self {
            ClassItem::Single(ch) => c == ch,
            ClassItem::Range(a, b) => c >= a && c <= b,
            ClassItem::Digit => c.is_ascii_digit(),
            ClassItem::Word => c.is_ascii_alphanumeric() || c == '_',
        }
    }
}

#[derive(Debug, Clone)]
pub enum Node {
    Literal(char),
    Digit,
    Word,
    Any,
    CharClass { negated: bool, items: Vec<ClassItem> },
    AnchorStart,
    AnchorEnd,
    Group { id: usize, branches: Vec<Vec<Node>> },
    Backref(usize),
    Repeat {
        node: Box<Node>,
        min: usize,
        max: Option<usize>,
    },
}

#[derive(Debug, Clone)]
pub struct Regex {
    branches: Vec<Vec<Node>>,
    num_groups: usize,
}

impl Regex {
    pub fn compile(pattern: &str) -> Result<Self, String> {
        let chars: Vec<char> = pattern.chars().collect();
        let mut p = Parser {
            chars: &chars,
            pos: 0,
            next_group_id: 1,
        };
        let branches = p.parse_alternation(false)?;
        Ok(Self {
            branches,
            num_groups: p.next_group_id - 1,
        })
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.find_first(text).is_some()
    }

    /// Find the leftmost match `(start_char_idx, end_char_idx)` in `text`.
    pub fn find_first(&self, text: &str) -> Option<(usize, usize)> {
        let chars: Vec<char> = text.chars().collect();
        self.find_from(&chars, 0)
    }

    /// Find all non-overlapping matches as `(start_char_idx, end_char_idx)` (for `-o`).
    pub fn find_all(&self, text: &str) -> Vec<(usize, usize)> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let mut pos = 0;
        while pos <= chars.len() {
            match self.find_from(&chars, pos) {
                Some((s, e)) => {
                    out.push((s, e));
                    pos = if e > s { e } else { s + 1 };
                }
                None => break,
            }
        }
        out
    }

    fn find_from(&self, chars: &[char], from: usize) -> Option<(usize, usize)> {
        for start in from..=chars.len() {
            let caps = vec![None; self.num_groups];
            for branch in &self.branches {
                let results = match_seq(chars, start, branch, &caps);
                if let Some((end, _)) = results.into_iter().next() {
                    return Some((start, end));
                }
            }
        }
        None
    }
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
    next_group_id: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn parse_alternation(&mut self, in_group: bool) -> Result<Vec<Vec<Node>>, String> {
        let mut branches = Vec::new();
        branches.push(self.parse_sequence(in_group)?);
        while self.peek() == Some('|') {
            self.pos += 1;
            branches.push(self.parse_sequence(in_group)?);
        }
        Ok(branches)
    }

    fn parse_sequence(&mut self, in_group: bool) -> Result<Vec<Node>, String> {
        let mut nodes = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || (in_group && c == ')') {
                break;
            }
            let atom = self.parse_atom()?;
            let quantified = self.parse_quantifier(atom)?;
            nodes.push(quantified);
        }
        Ok(nodes)
    }

    fn parse_atom(&mut self) -> Result<Node, String> {
        let c = self.next().ok_or("unexpected end of pattern")?;
        match c {
            '^' => Ok(Node::AnchorStart),
            '$' => Ok(Node::AnchorEnd),
            '.' => Ok(Node::Any),
            '\\' => {
                let esc = self.next().ok_or("trailing backslash in pattern")?;
                match esc {
                    'd' => Ok(Node::Digit),
                    'w' => Ok(Node::Word),
                    '1'..='9' => {
                        let mut num = (esc as usize) - ('0' as usize);
                        while let Some(d @ '0'..='9') = self.peek() {
                            num = num * 10 + ((d as usize) - ('0' as usize));
                            self.pos += 1;
                        }
                        Ok(Node::Backref(num))
                    }
                    other => Ok(Node::Literal(other)),
                }
            }
            '[' => self.parse_char_class(),
            '(' => {
                let id = self.next_group_id;
                self.next_group_id += 1;
                let branches = self.parse_alternation(true)?;
                if self.next() != Some(')') {
                    return Err("unclosed '(' in pattern".to_string());
                }
                Ok(Node::Group { id, branches })
            }
            other => Ok(Node::Literal(other)),
        }
    }

    fn parse_char_class(&mut self) -> Result<Node, String> {
        let negated = if self.peek() == Some('^') {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == ']' && !items.is_empty() {
                self.pos += 1;
                return Ok(Node::CharClass { negated, items });
            }
            self.pos += 1;
            if c == '\\' {
                let esc = self.next().ok_or("unterminated escape in character class")?;
                match esc {
                    'd' => items.push(ClassItem::Digit),
                    'w' => items.push(ClassItem::Word),
                    other => items.push(ClassItem::Single(other)),
                }
            } else if self.peek() == Some('-') && self.chars.get(self.pos + 1) != Some(&']') {
                self.pos += 1; // skip '-'
                let end = self.next().ok_or("unterminated range in character class")?;
                items.push(ClassItem::Range(c, end));
            } else {
                items.push(ClassItem::Single(c));
            }
        }
        Err("unclosed '[' in pattern".to_string())
    }

    fn parse_quantifier(&mut self, atom: Node) -> Result<Node, String> {
        match self.peek() {
            Some('+') => {
                self.pos += 1;
                Ok(Node::Repeat {
                    node: Box::new(atom),
                    min: 1,
                    max: None,
                })
            }
            Some('?') => {
                self.pos += 1;
                Ok(Node::Repeat {
                    node: Box::new(atom),
                    min: 0,
                    max: Some(1),
                })
            }
            Some('*') => {
                self.pos += 1;
                Ok(Node::Repeat {
                    node: Box::new(atom),
                    min: 0,
                    max: None,
                })
            }
            Some('{') => {
                let save = self.pos;
                self.pos += 1;
                if let Some((min, max)) = self.try_parse_brace_quantifier() {
                    Ok(Node::Repeat {
                        node: Box::new(atom),
                        min,
                        max,
                    })
                } else {
                    self.pos = save;
                    Ok(atom)
                }
            }
            _ => Ok(atom),
        }
    }

    fn try_parse_brace_quantifier(&mut self) -> Option<(usize, Option<usize>)> {
        let min = self.read_usize()?;
        match self.peek()? {
            '}' => {
                self.pos += 1;
                Some((min, Some(min)))
            }
            ',' => {
                self.pos += 1;
                if self.peek() == Some('}') {
                    self.pos += 1;
                    Some((min, None))
                } else {
                    let max = self.read_usize()?;
                    if self.peek() == Some('}') {
                        self.pos += 1;
                        Some((min, Some(max)))
                    } else {
                        None
                    }
                }
            }
            _ => None,
        }
    }

    fn read_usize(&mut self) -> Option<usize> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        let s: String = self.chars[start..self.pos].iter().collect();
        s.parse::<usize>().ok()
    }
}

type Captures = Vec<Option<(usize, usize)>>;

/// Match a sequence of AST nodes starting at `pos`, returning all valid `(end_pos, captures)`
/// ordered greedily (longest match first).
fn match_seq(chars: &[char], pos: usize, nodes: &[Node], caps: &Captures) -> Vec<(usize, Captures)> {
    if nodes.is_empty() {
        return vec![(pos, caps.clone())];
    }
    let first_matches = match_node(chars, pos, &nodes[0], caps);
    if nodes.len() == 1 {
        return first_matches;
    }
    let mut out = Vec::new();
    for (next_pos, next_caps) in first_matches {
        let rest = match_seq(chars, next_pos, &nodes[1..], &next_caps);
        out.extend(rest);
    }
    out
}

fn match_node(chars: &[char], pos: usize, node: &Node, caps: &Captures) -> Vec<(usize, Captures)> {
    match node {
        Node::Literal(ch) => {
            if chars.get(pos) == Some(ch) {
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::Digit => {
            if chars.get(pos).map(|c| c.is_ascii_digit()).unwrap_or(false) {
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::Word => {
            if chars
                .get(pos)
                .map(|c| c.is_ascii_alphanumeric() || *c == '_')
                .unwrap_or(false)
            {
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::Any => {
            if chars.get(pos).map(|&c| c != '\n').unwrap_or(false) {
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::CharClass { negated, items } => {
            let Some(&c) = chars.get(pos) else {
                return Vec::new();
            };
            let hit = items.iter().any(|it| it.matches(c));
            if hit != *negated {
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::AnchorStart => {
            if pos == 0 {
                vec![(pos, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::AnchorEnd => {
            if pos == chars.len() {
                vec![(pos, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::Group { id, branches } => {
            let mut out = Vec::new();
            for branch in branches {
                for (end_pos, mut next_caps) in match_seq(chars, pos, branch, caps) {
                    if *id >= 1 && *id <= next_caps.len() {
                        next_caps[*id - 1] = Some((pos, end_pos));
                    }
                    out.push((end_pos, next_caps));
                }
            }
            out
        }
        Node::Backref(id) => {
            let Some(Some((cs, ce))) = caps.get(id.wrapping_sub(1)) else {
                return Vec::new();
            };
            let captured = &chars[*cs..*ce];
            if pos + captured.len() <= chars.len()
                && &chars[pos..pos + captured.len()] == captured
            {
                vec![(pos + captured.len(), caps.clone())]
            } else {
                Vec::new()
            }
        }
        Node::Repeat { node, min, max } => {
            match_repeat(chars, pos, node, *min, *max, 0, caps)
        }
    }
}

fn match_repeat(
    chars: &[char],
    pos: usize,
    node: &Node,
    min: usize,
    max: Option<usize>,
    count: usize,
    caps: &Captures,
) -> Vec<(usize, Captures)> {
    let mut out = Vec::new();

    // Greedy: try matching one more repetition first (if allowed by `max`).
    let can_more = max.map(|m| count < m).unwrap_or(true);
    if can_more {
        let step_results = match_node(chars, pos, node, caps);
        for (next_pos, next_caps) in step_results {
            // Prevent infinite recursion on zero-width repetitions after `min` is satisfied.
            if next_pos == pos && count >= min {
                continue;
            }
            let deeper = match_repeat(chars, next_pos, node, min, max, count + 1, &next_caps);
            out.extend(deeper);
        }
    }

    // Then allow stopping at the current repetition count if `count >= min`.
    if count >= min {
        out.push((pos, caps.clone()));
    }

    out
}
