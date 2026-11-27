use crate::ast::{BinaryOpKind, DropAggregation, DropDirection, FormulaNode, WeightedItem};
use crate::error::ParseError;
use crate::model::{RoundingMode, RoundingPolicy};
use crate::validate::{MAX_AST_DEPTH, MAX_AST_NODES, MAX_FORMULA_LEN};
use gradecore_common::{EvalId, NodeId};
use rust_decimal::Decimal;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Number(Decimal),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    pos: usize,
}

fn tokenize(input: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match b {
            b'+' => {
                tokens.push(Token {
                    kind: TokenKind::Plus,
                    pos: i,
                });
                i += 1;
            }
            b'-' => {
                tokens.push(Token {
                    kind: TokenKind::Minus,
                    pos: i,
                });
                i += 1;
            }
            b'*' => {
                tokens.push(Token {
                    kind: TokenKind::Star,
                    pos: i,
                });
                i += 1;
            }
            b'/' => {
                tokens.push(Token {
                    kind: TokenKind::Slash,
                    pos: i,
                });
                i += 1;
            }
            b'(' => {
                tokens.push(Token {
                    kind: TokenKind::LParen,
                    pos: i,
                });
                i += 1;
            }
            b')' => {
                tokens.push(Token {
                    kind: TokenKind::RParen,
                    pos: i,
                });
                i += 1;
            }
            b',' => {
                tokens.push(Token {
                    kind: TokenKind::Comma,
                    pos: i,
                });
                i += 1;
            }
            b'0'..=b'9' => {
                let start = i;
                let mut seen_dot = false;
                while i < bytes.len() {
                    if bytes[i].is_ascii_digit() {
                        i += 1;
                    } else if bytes[i] == b'.' && !seen_dot {
                        seen_dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                let literal = &input[start..i];
                let mut val =
                    Decimal::from_str(literal).map_err(|_| ParseError::InvalidNumber {
                        literal: literal.to_owned(),
                        pos: start,
                    })?;
                if i < bytes.len() && bytes[i] == b'%' {
                    val = val.checked_div(Decimal::from(100)).ok_or_else(|| {
                        ParseError::InvalidNumber {
                            literal: format!("{literal}%"),
                            pos: start,
                        }
                    })?;
                    i += 1;
                }
                tokens.push(Token {
                    kind: TokenKind::Number(val),
                    pos: start,
                });
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-')
                {
                    // Treat `-` inside an identifier only if followed by alphanumeric?
                    // Safer: do not consume `-` in DSL so `EP-1` parses as subtraction!
                    if bytes[i] == b'-' {
                        break;
                    }
                    i += 1;
                }
                tokens.push(Token {
                    kind: TokenKind::Ident(input[start..i].to_owned()),
                    pos: start,
                });
            }
            _ => {
                let ch = input[i..].chars().next().unwrap_or('?');
                return Err(ParseError::UnexpectedChar { ch, pos: i });
            }
        }
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        pos: input.len(),
    });
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    next_id: usize,
    node_count: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            next_id: 0,
            node_count: 0,
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn bump(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn alloc_id(&mut self, prefix: &str) -> Result<NodeId, ParseError> {
        self.node_count += 1;
        if self.node_count > MAX_AST_NODES {
            return Err(ParseError::MaxNodesExceeded { max: MAX_AST_NODES });
        }
        self.next_id += 1;
        Ok(NodeId::new(format!("{prefix}_{}", self.next_id)))
    }

    fn check_depth(depth: usize) -> Result<(), ParseError> {
        if depth > MAX_AST_DEPTH {
            return Err(ParseError::MaxDepthExceeded { max: MAX_AST_DEPTH });
        }
        Ok(())
    }

    fn parse_expr(&mut self, depth: usize) -> Result<FormulaNode, ParseError> {
        Self::check_depth(depth)?;
        let mut lhs = self.parse_term(depth + 1)?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinaryOpKind::Add,
                TokenKind::Minus => BinaryOpKind::Sub,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_term(depth + 1)?;
            let id = self.alloc_id("bin")?;
            lhs = FormulaNode::BinaryOp {
                id,
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_term(&mut self, depth: usize) -> Result<FormulaNode, ParseError> {
        Self::check_depth(depth)?;
        let mut lhs = self.parse_unary(depth + 1)?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinaryOpKind::Mul,
                TokenKind::Slash => BinaryOpKind::Div,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_unary(depth + 1)?;
            let id = self.alloc_id("bin")?;
            lhs = FormulaNode::BinaryOp {
                id,
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self, depth: usize) -> Result<FormulaNode, ParseError> {
        Self::check_depth(depth)?;
        if self.peek().kind == TokenKind::Minus {
            self.bump();
            let rhs = self.parse_unary(depth + 1)?;
            let zero_id = self.alloc_id("const")?;
            let sub_id = self.alloc_id("neg")?;
            return Ok(FormulaNode::BinaryOp {
                id: sub_id,
                op: BinaryOpKind::Sub,
                lhs: Box::new(FormulaNode::Constant {
                    id: zero_id,
                    value: Decimal::ZERO,
                }),
                rhs: Box::new(rhs),
            });
        }
        if self.peek().kind == TokenKind::Plus {
            self.bump();
            return self.parse_unary(depth + 1);
        }
        self.parse_primary(depth + 1)
    }

    fn parse_primary(&mut self, depth: usize) -> Result<FormulaNode, ParseError> {
        Self::check_depth(depth)?;
        let tok = self.bump();
        match tok.kind {
            TokenKind::Number(value) => {
                let id = self.alloc_id("const")?;
                Ok(FormulaNode::Constant { id, value })
            }
            TokenKind::Ident(name) => {
                if self.peek().kind == TokenKind::LParen {
                    self.parse_call(&name, tok.pos, depth + 1)
                } else {
                    let id = self.alloc_id("ref")?;
                    Ok(FormulaNode::EvalRef {
                        id,
                        eval_id: EvalId::from(name),
                    })
                }
            }
            TokenKind::LParen => {
                let expr = self.parse_expr(depth + 1)?;
                let close = self.bump();
                if close.kind != TokenKind::RParen {
                    return Err(ParseError::UnexpectedToken {
                        found: format!("{:?}", close.kind),
                        expected: "')'".to_owned(),
                        pos: close.pos,
                    });
                }
                Ok(expr)
            }
            other => Err(ParseError::UnexpectedToken {
                found: format!("{other:?}"),
                expected: "number, identifier, or '('".to_owned(),
                pos: tok.pos,
            }),
        }
    }

    fn parse_arg_list(&mut self, depth: usize) -> Result<Vec<FormulaNode>, ParseError> {
        let lparen = self.bump();
        debug_assert_eq!(lparen.kind, TokenKind::LParen);
        let mut args = Vec::new();
        if self.peek().kind == TokenKind::RParen {
            self.bump();
            return Ok(args);
        }
        loop {
            args.push(self.parse_expr(depth + 1)?);
            match self.peek().kind {
                TokenKind::Comma => {
                    self.bump();
                }
                TokenKind::RParen => {
                    self.bump();
                    break;
                }
                _ => {
                    let bad = self.peek();
                    return Err(ParseError::UnexpectedToken {
                        found: format!("{:?}", bad.kind),
                        expected: "',' or ')'".to_owned(),
                        pos: bad.pos,
                    });
                }
            }
        }
        Ok(args)
    }

    fn parse_call(
        &mut self,
        name: &str,
        pos: usize,
        depth: usize,
    ) -> Result<FormulaNode, ParseError> {
        Self::check_depth(depth)?;
        let upper = name.to_ascii_uppercase();
        let args = self.parse_arg_list(depth + 1)?;
        match upper.as_str() {
            "AVG" | "SIMPLE_AVG" | "PROM" => {
                if args.is_empty() {
                    return Err(ParseError::InvalidArgCount {
                        name: name.to_owned(),
                        expected: ">= 1".to_owned(),
                        actual: 0,
                    });
                }
                let id = self.alloc_id("avg")?;
                Ok(FormulaNode::SimpleAverage {
                    id,
                    label: upper,
                    items: args,
                    rounding: None,
                })
            }
            "DROP_LOWEST" | "DROP_HIGHEST" => {
                if args.len() < 3 {
                    return Err(ParseError::InvalidArgCount {
                        name: name.to_owned(),
                        expected: ">= 3 (count, item1, item2, ...)".to_owned(),
                        actual: args.len(),
                    });
                }
                let mut iter = args.into_iter();
                let count_node = iter.next().expect("checked len >= 3");
                let count = match count_node {
                    FormulaNode::Constant { value, .. }
                        if value.fract().is_zero() && !value.is_sign_negative() =>
                    {
                        usize::try_from(value.trunc().mantissa()).map_err(|_| {
                            ParseError::InvalidArg {
                                name: name.to_owned(),
                                reason: "drop count too large".to_owned(),
                            }
                        })?
                    }
                    _ => {
                        return Err(ParseError::InvalidArg {
                            name: name.to_owned(),
                            reason: "first argument must be a non-negative integer constant"
                                .to_owned(),
                        });
                    }
                };
                let items = iter
                    .map(|node| WeightedItem {
                        weight: Decimal::ONE,
                        node,
                    })
                    .collect();
                let direction = if upper == "DROP_LOWEST" {
                    DropDirection::Lowest
                } else {
                    DropDirection::Highest
                };
                let id = self.alloc_id("drop")?;
                Ok(FormulaNode::DropExtremes {
                    id,
                    label: upper,
                    direction,
                    count,
                    items,
                    min_remaining: 1,
                    aggregation: DropAggregation::SimpleAverage,
                    rounding: None,
                })
            }
            "MIN" | "MAX" => {
                if args.len() < 2 {
                    return Err(ParseError::InvalidArgCount {
                        name: name.to_owned(),
                        expected: ">= 2".to_owned(),
                        actual: args.len(),
                    });
                }
                let op = if upper == "MIN" {
                    BinaryOpKind::Min
                } else {
                    BinaryOpKind::Max
                };
                let mut iter = args.into_iter();
                let mut acc = iter.next().expect("checked len >= 2");
                for next in iter {
                    let id = self.alloc_id("minmax")?;
                    acc = FormulaNode::BinaryOp {
                        id,
                        op,
                        lhs: Box::new(acc),
                        rhs: Box::new(next),
                    };
                }
                Ok(acc)
            }
            "CLAMP" => {
                if args.len() != 3 {
                    return Err(ParseError::InvalidArgCount {
                        name: name.to_owned(),
                        expected: "3 (expr, min, max)".to_owned(),
                        actual: args.len(),
                    });
                }
                let mut iter = args.into_iter();
                let child = iter.next().expect("3 args");
                let min = match iter.next().expect("3 args") {
                    FormulaNode::Constant { value, .. } => value,
                    _ => {
                        return Err(ParseError::InvalidArg {
                            name: name.to_owned(),
                            reason: "min bound must be a decimal constant".to_owned(),
                        });
                    }
                };
                let max = match iter.next().expect("3 args") {
                    FormulaNode::Constant { value, .. } => value,
                    _ => {
                        return Err(ParseError::InvalidArg {
                            name: name.to_owned(),
                            reason: "max bound must be a decimal constant".to_owned(),
                        });
                    }
                };
                let id = self.alloc_id("clamp")?;
                Ok(FormulaNode::Clamp {
                    id,
                    child: Box::new(child),
                    min,
                    max,
                })
            }
            "ROUND" => {
                if args.len() != 2 {
                    return Err(ParseError::InvalidArgCount {
                        name: name.to_owned(),
                        expected: "2 (expr, decimals)".to_owned(),
                        actual: args.len(),
                    });
                }
                let mut iter = args.into_iter();
                let child = iter.next().expect("2 args");
                let scale = match iter.next().expect("2 args") {
                    FormulaNode::Constant { value, .. }
                        if value.fract().is_zero() && !value.is_sign_negative() =>
                    {
                        u32::try_from(value.trunc().mantissa()).map_err(|_| {
                            ParseError::InvalidArg {
                                name: name.to_owned(),
                                reason: "rounding scale too large".to_owned(),
                            }
                        })?
                    }
                    _ => {
                        return Err(ParseError::InvalidArg {
                            name: name.to_owned(),
                            reason: "decimals must be a non-negative integer constant".to_owned(),
                        });
                    }
                };
                let id = self.alloc_id("round")?;
                Ok(FormulaNode::Round {
                    id,
                    child: Box::new(child),
                    policy: RoundingPolicy {
                        mode: RoundingMode::HalfUp,
                        scale,
                    },
                })
            }
            _ => Err(ParseError::UnknownFunction {
                name: name.to_owned(),
                pos,
            }),
        }
    }
}

/// Safely parses a custom academic formula string into a declarative `FormulaNode` AST.
///
/// Supports optional leading assignment prefix (e.g., `PF = 0.3*EP + 0.3*EF + 0.4*EC`),
/// percentages (`30%`), arithmetic (`+`, `-`, `*`, `/`), parentheses, and safe built-in
/// academic functions (`AVG`/`PROM`, `DROP_LOWEST`, `DROP_HIGHEST`, `MIN`, `MAX`, `CLAMP`, `ROUND`).
pub fn parse_formula(input: &str) -> Result<FormulaNode, ParseError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ParseError::EmptyFormula);
    }
    if trimmed.len() > MAX_FORMULA_LEN {
        return Err(ParseError::FormulaTooLong {
            actual: trimmed.len(),
            max: MAX_FORMULA_LEN,
        });
    }

    // Strip optional LHS label such as `PF = ...` or `NF = ...`
    let rhs = if let Some((lhs, rest)) = trimmed.split_once('=') {
        let lhs_trim = lhs.trim();
        if !lhs_trim.is_empty() && EvalId::is_valid(lhs_trim) {
            rest.trim()
        } else {
            return Err(ParseError::UnexpectedChar {
                ch: '=',
                pos: lhs.len(),
            });
        }
    } else {
        trimmed
    };

    if rhs.is_empty() {
        return Err(ParseError::EmptyFormula);
    }

    let tokens = tokenize(rhs)?;
    let mut parser = Parser::new(tokens);
    let expr = parser.parse_expr(1)?;
    if parser.peek().kind != TokenKind::Eof {
        let tok = parser.peek();
        return Err(ParseError::UnexpectedToken {
            found: format!("{:?}", tok.kind),
            expected: "end of formula".to_owned(),
            pos: tok.pos,
        });
    }
    Ok(expr)
}
