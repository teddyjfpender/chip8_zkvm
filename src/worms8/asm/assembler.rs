//! WORMS-8 Assembler
//!
//! Assembles WORMS-8 assembly language to bytecode.
//!
//! # Syntax
//!
//! ```text
//! ; Comment
//! .org 0x200          ; Set origin address
//! .equ CONST, 100     ; Define constant
//!
//! label:              ; Define label
//!     LD V0, 5        ; Load immediate
//!     LD V1, V0       ; Copy register
//!     ADD V0, V1      ; Add registers
//!     JP label        ; Jump to label
//!     CALL subroutine ; Call subroutine
//!
//! ; Extended WORMS-8 opcodes (F0XX range)
//!
//! ; Display (F00X):
//!     CLS256 V0              ; F000 - Clear to color
//!     PSET V0, V1, V2        ; F002 - Set pixel
//!     LINE V0, V1, V2, V3, V4; F004 - Draw line
//!
//! ; Terrain (F01X):
//!     EXPLODE V0, V1, V2     ; F010 - Terrain explosion
//!     COLLAPSE V0            ; F011 - Collapse column
//!     TSAMPLE V0, V1, V2     ; F012 - Sample terrain
//!     TLINE V0, V1, V2, V3   ; F013 - Line of sight
//!
//! ; Physics (F02X):
//!     SETVEL V0, V1          ; F020 - Set velocity
//!     ADDVEL V0, V1          ; F021 - Add to velocity
//!     STEP                   ; F022 - Apply physics step
//!     BOUNCE NN              ; F023 - Bounce with elasticity
//!
//! ; Math (F03X):
//!     ADD16 X0, V0, V1       ; F030 - 16-bit add
//!     SUB16 X0, V0, V1       ; F031 - 16-bit subtract
//!     MUL8 V0, V1            ; F032 - 8x8 multiply to ACC
//!     DIV16 V0               ; F03A - ACC / Vx (uses 0x3A to avoid BCD conflict)
//!     SIN V0                 ; F034 - Sine lookup
//!     COS V0                 ; F035 - Cosine lookup
//!
//! ; Address (F04X) - WORMS-8 Extensions:
//!     SUBI V0                ; F040 - I = I - Vx
//!     LDAI base, V0, shift   ; F041 - I = base + (Vx << shift)
//!     LDIO V0, NN            ; F042 - Vx = [I + NN] (I unchanged)
//!     STIO V0, NN            ; F043 - [I + NN] = Vx (I unchanged)
//!     LDI addr               ; F044 - I = addr (full 16-bit address)
//!
//! ; Control (F05X) - WORMS-8 Extensions:
//!     DJNZ V0, label         ; F050 - Decrement and jump if not zero
//!     JPGT V0, V1, label     ; F051 - Jump if Vx > Vy
//!     JPLT V0, V1, label     ; F052 - Jump if Vx < Vy
//!
//! ; Extra Math (F06X) - WORMS-8 Extensions:
//!     MOD V0, V1             ; F060 - Vx = Vx mod Vy
//!     NEG V0                 ; F061 - Vx = -Vx
//!     ABS V0                 ; F062 - Vx = |Vx|
//!     MIN V0, V1             ; F063 - Vx = min(Vx, Vy)
//!     MAX V0, V1             ; F064 - Vx = max(Vx, Vy)
//!     SGN V0                 ; F065 - Vx = sign(Vx) (-1, 0, 1)
//! ```

use std::collections::HashMap;

/// Assembler error types
#[derive(Debug, Clone)]
pub enum AssemblerError {
    /// Unknown instruction
    UnknownInstruction(String, usize),
    /// Invalid operand
    InvalidOperand(String, usize),
    /// Undefined label
    UndefinedLabel(String, usize),
    /// Duplicate label
    DuplicateLabel(String, usize),
    /// Address out of range
    AddressOutOfRange(u32, usize),
    /// Syntax error
    SyntaxError(String, usize),
}

impl std::fmt::Display for AssemblerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssemblerError::UnknownInstruction(s, line) => {
                write!(f, "line {}: unknown instruction '{}'", line, s)
            }
            AssemblerError::InvalidOperand(s, line) => {
                write!(f, "line {}: invalid operand '{}'", line, s)
            }
            AssemblerError::UndefinedLabel(s, line) => {
                write!(f, "line {}: undefined label '{}'", line, s)
            }
            AssemblerError::DuplicateLabel(s, line) => {
                write!(f, "line {}: duplicate label '{}'", line, s)
            }
            AssemblerError::AddressOutOfRange(addr, line) => {
                write!(f, "line {}: address 0x{:04X} out of range", line, addr)
            }
            AssemblerError::SyntaxError(s, line) => {
                write!(f, "line {}: syntax error: {}", line, s)
            }
        }
    }
}

impl std::error::Error for AssemblerError {}

/// Assembled instruction (may need label resolution)
#[derive(Debug, Clone)]
#[allow(dead_code)]
enum AsmInstr {
    /// Fixed bytes (no label reference)
    Bytes(Vec<u8>),
    /// Needs label resolution for 12-bit address (JP, CALL)
    LabelRef12 { opcode_hi: u8, label: String },
    /// Needs label resolution for 16-bit address (extended)
    LabelRef16 { prefix: Vec<u8>, label: String },
}

/// WORMS-8 Assembler
pub struct Assembler {
    /// Current origin address
    origin: u32,
    /// Current address during assembly
    current_addr: u32,
    /// Symbol table (labels and constants)
    symbols: HashMap<String, u32>,
    /// Pending instructions (first pass)
    instructions: Vec<(u32, usize, AsmInstr)>, // (address, line, instruction)
    /// Output bytecode
    output: Vec<u8>,
}

impl Assembler {
    /// Create a new assembler
    pub fn new() -> Self {
        Self {
            origin: 0x200,
            current_addr: 0x200,
            symbols: HashMap::new(),
            instructions: Vec::new(),
            output: Vec::new(),
        }
    }

    /// Assemble source code to bytecode
    pub fn assemble(&mut self, source: &str) -> Result<Vec<u8>, AssemblerError> {
        // First pass: collect labels and parse instructions
        self.first_pass(source)?;

        // Second pass: resolve labels and generate bytecode
        self.second_pass()?;

        Ok(self.output.clone())
    }

    /// First pass: collect labels, parse instructions
    fn first_pass(&mut self, source: &str) -> Result<(), AssemblerError> {
        for (line_num, line) in source.lines().enumerate() {
            let line_num = line_num + 1; // 1-indexed

            // Strip comments
            let line = if let Some(pos) = line.find(';') {
                &line[..pos]
            } else {
                line
            };
            let line = line.trim();

            if line.is_empty() {
                continue;
            }

            // Check for label
            if let Some(label_end) = line.find(':') {
                let label = line[..label_end].trim();
                if self.symbols.contains_key(label) {
                    return Err(AssemblerError::DuplicateLabel(label.to_string(), line_num));
                }
                self.symbols.insert(label.to_string(), self.current_addr);

                // Continue with rest of line after label
                let rest = line[label_end + 1..].trim();
                if rest.is_empty() {
                    continue;
                }
                self.parse_line(rest, line_num)?;
            } else {
                self.parse_line(line, line_num)?;
            }
        }

        Ok(())
    }

    /// Parse a single line (directive or instruction)
    fn parse_line(&mut self, line: &str, line_num: usize) -> Result<(), AssemblerError> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            return Ok(());
        }

        let mnemonic = tokens[0].to_uppercase();

        // Handle directives
        if mnemonic.starts_with('.') {
            return self.handle_directive(&mnemonic, &tokens[1..], line_num);
        }

        // Handle instruction
        let operands = if tokens.len() > 1 {
            tokens[1..].join(" ")
        } else {
            String::new()
        };

        self.parse_instruction(&mnemonic, &operands, line_num)
    }

    /// Handle assembler directives
    fn handle_directive(
        &mut self,
        directive: &str,
        args: &[&str],
        line_num: usize,
    ) -> Result<(), AssemblerError> {
        match directive {
            ".ORG" => {
                if args.is_empty() {
                    return Err(AssemblerError::SyntaxError(
                        ".org requires address".to_string(),
                        line_num,
                    ));
                }
                let addr = parse_number(args[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(args[0].to_string(), line_num))?;
                self.origin = addr;
                self.current_addr = addr;
            }
            ".EQU" => {
                if args.len() < 2 {
                    return Err(AssemblerError::SyntaxError(
                        ".equ requires name and value".to_string(),
                        line_num,
                    ));
                }
                let name = args[0].trim_end_matches(',');
                let value = parse_number(args[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(args[1].to_string(), line_num))?;
                self.symbols.insert(name.to_string(), value);
            }
            ".BYTE" | ".DB" => {
                for arg in args {
                    let val = parse_number(arg.trim_end_matches(','))
                        .ok_or_else(|| AssemblerError::InvalidOperand(arg.to_string(), line_num))?;
                    self.instructions.push((
                        self.current_addr,
                        line_num,
                        AsmInstr::Bytes(vec![val as u8]),
                    ));
                    self.current_addr += 1;
                }
            }
            ".WORD" | ".DW" => {
                for arg in args {
                    let val = parse_number(arg.trim_end_matches(','))
                        .ok_or_else(|| AssemblerError::InvalidOperand(arg.to_string(), line_num))?;
                    self.instructions.push((
                        self.current_addr,
                        line_num,
                        AsmInstr::Bytes(vec![(val >> 8) as u8, (val & 0xFF) as u8]),
                    ));
                    self.current_addr += 2;
                }
            }
            _ => {
                return Err(AssemblerError::UnknownInstruction(
                    directive.to_string(),
                    line_num,
                ))
            }
        }
        Ok(())
    }

    /// Parse an instruction
    fn parse_instruction(
        &mut self,
        mnemonic: &str,
        operands: &str,
        line_num: usize,
    ) -> Result<(), AssemblerError> {
        // Parse operands
        let ops: Vec<&str> = operands
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();

        let instr = match mnemonic {
            // ===== Standard CHIP-8 Instructions =====
            "CLS" => AsmInstr::Bytes(vec![0x00, 0xE0]),
            "RET" => AsmInstr::Bytes(vec![0x00, 0xEE]),
            "HALT" | "HLT" => AsmInstr::Bytes(vec![0x00, 0x00]),

            "JP" => {
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("JP requires address".to_string(), line_num));
                }
                if ops[0].to_uppercase().starts_with("V0") && ops.len() > 1 {
                    // JP V0, addr -> BNNN
                    if let Some(addr) = parse_number(ops[1]) {
                        AsmInstr::Bytes(vec![0xB0 | ((addr >> 8) & 0xF) as u8, (addr & 0xFF) as u8])
                    } else {
                        AsmInstr::LabelRef12 { opcode_hi: 0xB0, label: ops[1].to_string() }
                    }
                } else if let Some(addr) = parse_number(ops[0]) {
                    // JP addr -> 1NNN
                    AsmInstr::Bytes(vec![0x10 | ((addr >> 8) & 0xF) as u8, (addr & 0xFF) as u8])
                } else {
                    AsmInstr::LabelRef12 { opcode_hi: 0x10, label: ops[0].to_string() }
                }
            }

            "CALL" => {
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("CALL requires address".to_string(), line_num));
                }
                if let Some(addr) = parse_number(ops[0]) {
                    AsmInstr::Bytes(vec![0x20 | ((addr >> 8) & 0xF) as u8, (addr & 0xFF) as u8])
                } else {
                    AsmInstr::LabelRef12 { opcode_hi: 0x20, label: ops[0].to_string() }
                }
            }

            "SE" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("SE requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                if let Some(vy) = parse_register(ops[1]) {
                    // SE Vx, Vy -> 5XY0
                    AsmInstr::Bytes(vec![0x50 | vx, vy << 4])
                } else if let Some(kk) = self.resolve_value(ops[1]) {
                    // SE Vx, kk -> 3XKK
                    AsmInstr::Bytes(vec![0x30 | vx, kk as u8])
                } else {
                    return Err(AssemblerError::InvalidOperand(ops[1].to_string(), line_num));
                }
            }

            "SNE" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("SNE requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                if let Some(vy) = parse_register(ops[1]) {
                    // SNE Vx, Vy -> 9XY0
                    AsmInstr::Bytes(vec![0x90 | vx, vy << 4])
                } else if let Some(kk) = self.resolve_value(ops[1]) {
                    // SNE Vx, kk -> 4XKK
                    AsmInstr::Bytes(vec![0x40 | vx, kk as u8])
                } else {
                    return Err(AssemblerError::InvalidOperand(ops[1].to_string(), line_num));
                }
            }

            "LD" => self.parse_ld(&ops, line_num)?,

            "ADD" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("ADD requires 2 operands".to_string(), line_num));
                }
                if ops[0].to_uppercase() == "I" {
                    // ADD I, Vx -> FX1E
                    let vx = parse_register(ops[1])
                        .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                    AsmInstr::Bytes(vec![0xF0 | vx, 0x1E])
                } else {
                    let vx = parse_register(ops[0])
                        .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                    if let Some(vy) = parse_register(ops[1]) {
                        // ADD Vx, Vy -> 8XY4
                        AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0x4])
                    } else if let Some(kk) = self.resolve_value(ops[1]) {
                        // ADD Vx, kk -> 7XKK
                        AsmInstr::Bytes(vec![0x70 | vx, kk as u8])
                    } else {
                        return Err(AssemblerError::InvalidOperand(ops[1].to_string(), line_num));
                    }
                }
            }

            "SUB" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("SUB requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0x5])
            }

            "SUBN" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("SUBN requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0x7])
            }

            "OR" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("OR requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0x1])
            }

            "AND" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("AND requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0x2])
            }

            "XOR" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("XOR requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0x3])
            }

            "SHR" => {
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("SHR requires register".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = if ops.len() > 1 {
                    parse_register(ops[1]).unwrap_or(vx)
                } else {
                    vx
                };
                AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0x6])
            }

            "SHL" => {
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("SHL requires register".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = if ops.len() > 1 {
                    parse_register(ops[1]).unwrap_or(vx)
                } else {
                    vx
                };
                AsmInstr::Bytes(vec![0x80 | vx, (vy << 4) | 0xE])
            }

            "RND" => {
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("RND requires 2 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let kk = parse_number(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xC0 | vx, kk as u8])
            }

            "DRW" => {
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("DRW requires 3 operands".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let n = parse_number(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xD0 | vx, (vy << 4) | ((n & 0xF) as u8)])
            }

            "SKP" => {
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("SKP requires register".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xE0 | vx, 0x9E])
            }

            "SKNP" => {
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("SKNP requires register".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xE0 | vx, 0xA1])
            }

            // ===== Extended WORMS-8 Instructions =====

            // Display: F00X
            "CLS256" => AsmInstr::Bytes(vec![0xF0, 0x00, 0x00, 0xE0]),

            "PSET" => {
                // PSET Vx, Vy, color -> F002 XYcc
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("PSET requires Vx, Vy, color".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let color = parse_number(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x02, (vx << 4) | vy, color as u8])
            }

            "PGET" => {
                // PGET Vx, Vy, Vn -> F003 XYN0
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("PGET requires Vx, Vy, Vn".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vn = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x03, (vx << 4) | vy, vn << 4])
            }

            "LINE" => {
                // LINE Vx, Vy, Va, Vb (color in Vc) -> F004 XYAB
                if ops.len() < 4 {
                    return Err(AssemblerError::InvalidOperand("LINE requires Vx, Vy, Va, Vb".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let va = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                let vb = parse_register(ops[3])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[3].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x04, (vx << 4) | vy, (va << 4) | vb])
            }

            "RECT" => {
                // RECT Vx, Vy, Vw, Vh -> F008 XYWH
                if ops.len() < 4 {
                    return Err(AssemblerError::InvalidOperand("RECT requires Vx, Vy, Vw, Vh".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vw = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                let vh = parse_register(ops[3])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[3].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x08, (vx << 4) | vy, (vw << 4) | vh])
            }

            // Terrain: F01X
            "EXPLODE" => {
                // EXPLODE Vx, Vy, Vr -> F010 XYR0
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("EXPLODE requires Vx, Vy, Vr".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vr = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x10, (vx << 4) | vy, vr << 4])
            }

            "COLLAPSE" => {
                // COLLAPSE Vx -> F011 X000
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("COLLAPSE requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x11, vx << 4, 0x00])
            }

            "TSAMPLE" => {
                // TSAMPLE Vx, Vy, Vn -> F012 XYN0 (result in Vn: 0=air, 1=solid)
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("TSAMPLE requires Vx, Vy, Vn".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vn = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x12, (vx << 4) | vy, vn << 4])
            }

            "TLINE" => {
                // TLINE Vx, Vy, Va, Vb -> F013 XYAB (result in VF: 1=clear, 0=blocked)
                if ops.len() < 4 {
                    return Err(AssemblerError::InvalidOperand("TLINE requires Vx, Vy, Va, Vb".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let va = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                let vb = parse_register(ops[3])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[3].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x13, (vx << 4) | vy, (va << 4) | vb])
            }

            // Physics: F02X
            "SETVEL" => {
                // SETVEL Vx, Vy -> F020 XY00 (X0=Vx, X1=Vy)
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("SETVEL requires Vx, Vy".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x20, (vx << 4) | vy, 0x00])
            }

            "ADDVEL" => {
                // ADDVEL Vx, Vy -> F021 XY00 (X0+=Vx, X1+=Vy)
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("ADDVEL requires Vx, Vy".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x21, (vx << 4) | vy, 0x00])
            }

            "STEP" => {
                // STEP -> F022 0000 (apply velocity to X2,X3, collision in VF)
                AsmInstr::Bytes(vec![0xF0, 0x22, 0x00, 0x00])
            }

            "BOUNCE" => {
                // BOUNCE elasticity -> F023 00NN
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("BOUNCE requires elasticity".to_string(), line_num));
                }
                let elasticity = parse_number(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x23, 0x00, elasticity as u8])
            }

            // Math: F03X
            "ADD16" => {
                // ADD16 Xn, Vx, Vy -> F030 NXYN
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("ADD16 requires Xn, Vx, Vy".to_string(), line_num));
                }
                let xn = parse_extended_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vx = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vy = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x30, (xn << 4) | vx, (vy << 4) | xn])
            }

            "SUB16" => {
                // SUB16 Xn, Vx, Vy -> F031 NXYN
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("SUB16 requires Xn, Vx, Vy".to_string(), line_num));
                }
                let xn = parse_extended_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vx = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vy = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x31, (xn << 4) | vx, (vy << 4) | xn])
            }

            "MUL8" => {
                // MUL8 Vx, Vy -> F032 00XY (ACC = Vx * Vy)
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("MUL8 requires Vx, Vy".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x32, 0x00, (vx << 4) | vy])
            }

            "DIV16" => {
                // DIV16 Vx -> F03A 000X (ACC = ACC / Vx, VF = remainder)
                // Note: Uses 0x3A instead of 0x33 to avoid conflict with standard BCD (Fx33)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("DIV16 requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x3A, 0x00, vx])
            }

            "SIN" => {
                // SIN Vx -> F034 000X (ACC = sin(Vx) * 256)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("SIN requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x34, 0x00, vx])
            }

            "COS" => {
                // COS Vx -> F035 000X (ACC = cos(Vx) * 256)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("COS requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x35, 0x00, vx])
            }

            "LDXACC" => {
                // LDXACC Xn -> F036 N000 (Xn = ACC)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("LDXACC requires Xn".to_string(), line_num));
                }
                let xn = parse_extended_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x36, xn << 4, 0x00])
            }

            "STXACC" => {
                // STXACC Xn -> F037 N000 (ACC = Xn)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("STXACC requires Xn".to_string(), line_num));
                }
                let xn = parse_extended_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x37, xn << 4, 0x00])
            }

            "LDX16" => {
                // LDX16 Xn, Vx, Vy -> F038 NXY0 (Xn = Vx:Vy as 16-bit)
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("LDX16 requires Xn, Vx, Vy".to_string(), line_num));
                }
                let xn = parse_extended_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vx = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vy = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x38, (xn << 4) | vx, vy << 4])
            }

            "STX16" => {
                // STX16 Xn, Vx, Vy -> F039 NXY0 (Vx:Vy = Xn)
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("STX16 requires Xn, Vx, Vy".to_string(), line_num));
                }
                let xn = parse_extended_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vx = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let vy = parse_register(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x39, (xn << 4) | vx, vy << 4])
            }

            // ===== Address Operations (F04X) =====
            "SUBI" => {
                // SUBI Vx -> F040 0X00 (I = I - Vx)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("SUBI requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x40, vx, 0x00])
            }

            "LDAI" => {
                // LDAI base, Vx, shift -> F041 followed by base(16-bit) and XS
                // I = base + (Vx << shift)
                // Useful for array indexing: I = array_base + index * element_size
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("LDAI requires base, Vx, shift".to_string(), line_num));
                }
                let base = self.resolve_value(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vx = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                let shift = self.resolve_value(ops[2])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[2].to_string(), line_num))?;
                AsmInstr::Bytes(vec![
                    0xF0, 0x41,
                    (base >> 8) as u8, (base & 0xFF) as u8,
                    (vx << 4) | (shift as u8 & 0x0F), 0x00
                ])
            }

            "LDIO" => {
                // LDIO Vx, NN -> F042 XYNN (Vx = [I + NN], I unchanged)
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("LDIO requires Vx, offset".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let offset = self.resolve_value(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x42, (vx << 4) | ((offset >> 8) as u8 & 0x0F), (offset & 0xFF) as u8])
            }

            "STIO" => {
                // STIO Vx, NN -> F043 XYNN ([I + NN] = Vx, I unchanged)
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("STIO requires Vx, offset".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let offset = self.resolve_value(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x43, (vx << 4) | ((offset >> 8) as u8 & 0x0F), (offset & 0xFF) as u8])
            }

            "LDI" => {
                // LDI addr -> F044 HHHH (I = addr, full 16-bit address)
                // Extended version of LD I, addr for addresses > 0xFFF
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("LDI requires address".to_string(), line_num));
                }
                if let Some(addr) = self.resolve_value(ops[0]) {
                    AsmInstr::Bytes(vec![0xF0, 0x44, (addr >> 8) as u8, (addr & 0xFF) as u8])
                } else {
                    // Label reference
                    AsmInstr::LabelRef16 {
                        prefix: vec![0xF0, 0x44],
                        label: ops[0].to_string(),
                    }
                }
            }

            // ===== Control Flow Extensions (F05X) =====
            "DJNZ" => {
                // DJNZ Vx, label -> F070 0X00 followed by address
                // Decrement Vx, jump to label if Vx != 0
                // Note: Moved from F050 to F070 to avoid conflict with Fx55 LD [I], Vx
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("DJNZ requires Vx, label".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                if let Some(addr) = self.resolve_value(ops[1]) {
                    AsmInstr::Bytes(vec![0xF0, 0x70, vx, 0x00, (addr >> 8) as u8, (addr & 0xFF) as u8])
                } else {
                    AsmInstr::LabelRef16 {
                        prefix: vec![0xF0, 0x70, vx, 0x00],
                        label: ops[1].to_string(),
                    }
                }
            }

            "JPGT" => {
                // JPGT Vx, Vy, label -> F071 XY00 followed by address
                // Jump to label if Vx > Vy
                // Note: Moved from F051 to F071 to avoid conflict with Fx55 LD [I], Vx
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("JPGT requires Vx, Vy, label".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                if let Some(addr) = self.resolve_value(ops[2]) {
                    AsmInstr::Bytes(vec![0xF0, 0x71, (vx << 4) | vy, 0x00, (addr >> 8) as u8, (addr & 0xFF) as u8])
                } else {
                    AsmInstr::LabelRef16 {
                        prefix: vec![0xF0, 0x71, (vx << 4) | vy, 0x00],
                        label: ops[2].to_string(),
                    }
                }
            }

            "JPLT" => {
                // JPLT Vx, Vy, label -> F072 XY00 followed by address
                // Jump to label if Vx < Vy
                // Note: Moved from F052 to F072 to avoid conflict with Fx55 LD [I], Vx
                if ops.len() < 3 {
                    return Err(AssemblerError::InvalidOperand("JPLT requires Vx, Vy, label".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                if let Some(addr) = self.resolve_value(ops[2]) {
                    AsmInstr::Bytes(vec![0xF0, 0x72, (vx << 4) | vy, 0x00, (addr >> 8) as u8, (addr & 0xFF) as u8])
                } else {
                    AsmInstr::LabelRef16 {
                        prefix: vec![0xF0, 0x72, (vx << 4) | vy, 0x00],
                        label: ops[2].to_string(),
                    }
                }
            }

            // ===== Extra Math (F06X) =====
            "MOD" => {
                // MOD Vx, Vy -> F060 XY00 (Vx = Vx mod Vy)
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("MOD requires Vx, Vy".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x60, (vx << 4) | vy, 0x00])
            }

            "NEG" => {
                // NEG Vx -> F061 0X00 (Vx = -Vx, two's complement)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("NEG requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x61, vx, 0x00])
            }

            "ABS" => {
                // ABS Vx -> F062 0X00 (Vx = |Vx|)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("ABS requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x62, vx, 0x00])
            }

            "MIN" => {
                // MIN Vx, Vy -> F063 XY00 (Vx = min(Vx, Vy))
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("MIN requires Vx, Vy".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x63, (vx << 4) | vy, 0x00])
            }

            "MAX" => {
                // MAX Vx, Vy -> F064 XY00 (Vx = max(Vx, Vy))
                if ops.len() < 2 {
                    return Err(AssemblerError::InvalidOperand("MAX requires Vx, Vy".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                let vy = parse_register(ops[1])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[1].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x64, (vx << 4) | vy, 0x00])
            }

            "SGN" => {
                // SGN Vx -> F065 0X00 (Vx = sign(Vx): 0xFF if negative, 0 if zero, 1 if positive)
                if ops.is_empty() {
                    return Err(AssemblerError::InvalidOperand("SGN requires Vx".to_string(), line_num));
                }
                let vx = parse_register(ops[0])
                    .ok_or_else(|| AssemblerError::InvalidOperand(ops[0].to_string(), line_num))?;
                AsmInstr::Bytes(vec![0xF0, 0x65, vx, 0x00])
            }

            _ => {
                return Err(AssemblerError::UnknownInstruction(
                    mnemonic.to_string(),
                    line_num,
                ))
            }
        };

        let size = match &instr {
            AsmInstr::Bytes(b) => b.len(),
            AsmInstr::LabelRef12 { .. } => 2,
            AsmInstr::LabelRef16 { prefix, .. } => prefix.len() + 2,
        };

        self.instructions
            .push((self.current_addr, line_num, instr));
        self.current_addr += size as u32;

        Ok(())
    }

    /// Resolve a value from numeric literal or symbol table
    fn resolve_value(&self, s: &str) -> Option<u32> {
        // Try numeric literal first
        if let Some(val) = parse_number(s) {
            return Some(val);
        }
        // Try symbol table
        self.symbols.get(s).copied()
    }

    /// Parse LD instruction (many variants)
    fn parse_ld(&self, ops: &[&str], line_num: usize) -> Result<AsmInstr, AssemblerError> {
        if ops.len() < 2 {
            return Err(AssemblerError::InvalidOperand(
                "LD requires 2 operands".to_string(),
                line_num,
            ));
        }

        let dest = ops[0].to_uppercase();
        let src = ops[1].to_uppercase();

        // LD I, addr (numeric, symbol, or label)
        if dest == "I" {
            if let Some(addr) = self.resolve_value(ops[1]) {
                return Ok(AsmInstr::Bytes(vec![
                    0xA0 | ((addr >> 8) & 0xF) as u8,
                    (addr & 0xFF) as u8,
                ]));
            }
            // Fall back to label reference for forward references
            return Ok(AsmInstr::LabelRef12 {
                opcode_hi: 0xA0,
                label: ops[1].to_string(),
            });
        }

        // LD Vx, ...
        if let Some(vx) = parse_register(&dest) {
            // LD Vx, DT
            if src == "DT" {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x07]));
            }
            // LD Vx, K (wait for key)
            if src == "K" {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x0A]));
            }
            // LD Vx, [I]
            if src == "[I]" {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x65]));
            }
            // LD Vx, Vy
            if let Some(vy) = parse_register(&src) {
                return Ok(AsmInstr::Bytes(vec![0x80 | vx, vy << 4]));
            }
            // LD Vx, kk (numeric literal or symbol)
            if let Some(kk) = self.resolve_value(ops[1]) {
                return Ok(AsmInstr::Bytes(vec![0x60 | vx, kk as u8]));
            }
            return Err(AssemblerError::InvalidOperand(ops[1].to_string(), line_num));
        }

        // LD DT, Vx
        if dest == "DT" {
            if let Some(vx) = parse_register(&src) {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x15]));
            }
        }

        // LD ST, Vx
        if dest == "ST" {
            if let Some(vx) = parse_register(&src) {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x18]));
            }
        }

        // LD F, Vx (font sprite)
        if dest == "F" {
            if let Some(vx) = parse_register(&src) {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x29]));
            }
        }

        // LD B, Vx (BCD)
        if dest == "B" {
            if let Some(vx) = parse_register(&src) {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x33]));
            }
        }

        // LD [I], Vx
        if dest == "[I]" {
            if let Some(vx) = parse_register(&src) {
                return Ok(AsmInstr::Bytes(vec![0xF0 | vx, 0x55]));
            }
        }

        Err(AssemblerError::InvalidOperand(
            format!("{}, {}", ops[0], ops[1]),
            line_num,
        ))
    }

    /// Second pass: resolve labels and emit bytecode
    fn second_pass(&mut self) -> Result<(), AssemblerError> {
        // Calculate output size
        let max_addr = self
            .instructions
            .iter()
            .map(|(addr, _, instr)| {
                addr + match instr {
                    AsmInstr::Bytes(b) => b.len() as u32,
                    AsmInstr::LabelRef12 { .. } => 2,
                    AsmInstr::LabelRef16 { prefix, .. } => prefix.len() as u32 + 2,
                }
            })
            .max()
            .unwrap_or(self.origin);

        let output_size = (max_addr - self.origin) as usize;
        self.output = vec![0u8; output_size];

        // Emit instructions
        for (addr, line_num, instr) in &self.instructions {
            let offset = (*addr - self.origin) as usize;

            match instr {
                AsmInstr::Bytes(bytes) => {
                    for (i, &b) in bytes.iter().enumerate() {
                        if offset + i < self.output.len() {
                            self.output[offset + i] = b;
                        }
                    }
                }
                AsmInstr::LabelRef12 { opcode_hi, label } => {
                    let target = self
                        .symbols
                        .get(label)
                        .ok_or_else(|| AssemblerError::UndefinedLabel(label.clone(), *line_num))?;

                    if *target > 0xFFF {
                        return Err(AssemblerError::AddressOutOfRange(*target, *line_num));
                    }

                    self.output[offset] = opcode_hi | ((target >> 8) & 0xF) as u8;
                    self.output[offset + 1] = (*target & 0xFF) as u8;
                }
                AsmInstr::LabelRef16 { prefix, label } => {
                    let target = self
                        .symbols
                        .get(label)
                        .ok_or_else(|| AssemblerError::UndefinedLabel(label.clone(), *line_num))?;

                    for (i, &b) in prefix.iter().enumerate() {
                        self.output[offset + i] = b;
                    }
                    let addr_offset = prefix.len();
                    self.output[offset + addr_offset] = ((*target >> 8) & 0xFF) as u8;
                    self.output[offset + addr_offset + 1] = (*target & 0xFF) as u8;
                }
            }
        }

        Ok(())
    }
}

impl Default for Assembler {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse a register name (V0-VF)
fn parse_register(s: &str) -> Option<u8> {
    let s = s.to_uppercase();
    if s.starts_with('V') && s.len() >= 2 {
        let hex = &s[1..];
        u8::from_str_radix(hex, 16).ok().filter(|&v| v <= 15)
    } else {
        None
    }
}

/// Parse an extended register name (X0-X3)
fn parse_extended_register(s: &str) -> Option<u8> {
    let s = s.to_uppercase();
    if s.starts_with('X') && s.len() == 2 {
        let digit = s.chars().nth(1)?;
        let val = digit.to_digit(10)? as u8;
        if val <= 3 {
            Some(val)
        } else {
            None
        }
    } else {
        None
    }
}

/// Parse a number (decimal, hex with 0x, or binary with 0b)
fn parse_number(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.starts_with("0x") || s.starts_with("0X") {
        u32::from_str_radix(&s[2..], 16).ok()
    } else if s.starts_with("0b") || s.starts_with("0B") {
        u32::from_str_radix(&s[2..], 2).ok()
    } else if s.starts_with('#') {
        u32::from_str_radix(&s[1..], 16).ok()
    } else {
        s.parse().ok()
    }
}

/// Convenience function to assemble source code
pub fn assemble(source: &str) -> Result<Vec<u8>, AssemblerError> {
    let mut asm = Assembler::new();
    asm.assemble(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_program() {
        let source = r#"
            .org 0x200
            LD V0, 5
            LD V1, 10
            ADD V0, V1
            HALT
        "#;

        let bytes = assemble(source).unwrap();
        assert_eq!(bytes[0..2], [0x60, 0x05]); // LD V0, 5
        assert_eq!(bytes[2..4], [0x61, 0x0A]); // LD V1, 10
        assert_eq!(bytes[4..6], [0x80, 0x14]); // ADD V0, V1
        assert_eq!(bytes[6..8], [0x00, 0x00]); // HALT
    }

    #[test]
    fn test_labels() {
        let source = r#"
            .org 0x200
        start:
            LD V0, 0
        loop:
            ADD V0, 1
            SE V0, 10
            JP loop
            JP start
        "#;

        let bytes = assemble(source).unwrap();
        // JP loop should jump to 0x202
        assert_eq!(bytes[6..8], [0x12, 0x02]);
        // JP start should jump to 0x200
        assert_eq!(bytes[8..10], [0x12, 0x00]);
    }

    #[test]
    fn test_extended_opcodes() {
        let source = r#"
            .org 0x200
            EXPLODE V0, V1, V2
            TSAMPLE V3, V4, V5
            SIN V6
            MUL8 V7, V8
        "#;

        let bytes = assemble(source).unwrap();
        assert_eq!(bytes[0..4], [0xF0, 0x10, 0x01, 0x20]); // EXPLODE V0, V1, V2
        assert_eq!(bytes[4..8], [0xF0, 0x12, 0x34, 0x50]); // TSAMPLE V3, V4, V5
        assert_eq!(bytes[8..12], [0xF0, 0x34, 0x00, 0x06]); // SIN V6
        assert_eq!(bytes[12..16], [0xF0, 0x32, 0x00, 0x78]); // MUL8 V7, V8
    }

    #[test]
    fn test_call_and_ret() {
        let source = r#"
            .org 0x200
            CALL subroutine
            HALT
        subroutine:
            LD V0, 42
            RET
        "#;

        let bytes = assemble(source).unwrap();
        // CALL subroutine (0x204)
        assert_eq!(bytes[0..2], [0x22, 0x04]);
        // HALT
        assert_eq!(bytes[2..4], [0x00, 0x00]);
        // LD V0, 42
        assert_eq!(bytes[4..6], [0x60, 0x2A]);
        // RET
        assert_eq!(bytes[6..8], [0x00, 0xEE]);
    }

    #[test]
    fn test_address_extensions() {
        let source = r#"
            .org 0x200
            SUBI V5              ; I = I - V5
            LDIO V3, 12          ; V3 = [I + 12]
            STIO V7, 24          ; [I + 24] = V7
        "#;

        let bytes = assemble(source).unwrap();
        // SUBI V5 -> F040 0500
        assert_eq!(bytes[0..4], [0xF0, 0x40, 0x05, 0x00]);
        // LDIO V3, 12 -> F042 300C
        assert_eq!(bytes[4..8], [0xF0, 0x42, 0x30, 0x0C]);
        // STIO V7, 24 -> F043 7018
        assert_eq!(bytes[8..12], [0xF0, 0x43, 0x70, 0x18]);
    }

    #[test]
    fn test_control_flow_extensions() {
        let source = r#"
            .org 0x200
        loop:
            ADD V0, 1
            DJNZ V0, loop        ; Decrement V0, jump if not zero
            HALT
        "#;

        let bytes = assemble(source).unwrap();
        // ADD V0, 1
        assert_eq!(bytes[0..2], [0x70, 0x01]);
        // DJNZ V0, loop (0x200) -> F070 0000 0200 (moved from F050 to F070)
        assert_eq!(bytes[2..8], [0xF0, 0x70, 0x00, 0x00, 0x02, 0x00]);
        // HALT
        assert_eq!(bytes[8..10], [0x00, 0x00]);
    }

    #[test]
    fn test_comparison_jumps() {
        let source = r#"
            .org 0x200
            JPGT V2, V3, greater ; Jump if V2 > V3
            JPLT V4, V5, lesser  ; Jump if V4 < V5
            HALT
        greater:
            LD V0, 1
            RET
        lesser:
            LD V0, 2
            RET
        "#;

        let bytes = assemble(source).unwrap();
        // JPGT V2, V3, greater (0x20E) -> F071 2300 020E (moved from F051 to F071)
        assert_eq!(bytes[0..6], [0xF0, 0x71, 0x23, 0x00, 0x02, 0x0E]);
        // JPLT V4, V5, lesser (0x212) -> F072 4500 0212 (moved from F052 to F072)
        assert_eq!(bytes[6..12], [0xF0, 0x72, 0x45, 0x00, 0x02, 0x12]);
    }

    #[test]
    fn test_math_extensions() {
        let source = r#"
            .org 0x200
            MOD V0, V1           ; V0 = V0 mod V1
            NEG V2               ; V2 = -V2
            ABS V3               ; V3 = |V3|
            MIN V4, V5           ; V4 = min(V4, V5)
            MAX V6, V7           ; V6 = max(V6, V7)
            SGN V8               ; V8 = sign(V8)
        "#;

        let bytes = assemble(source).unwrap();
        // MOD V0, V1 -> F060 0100
        assert_eq!(bytes[0..4], [0xF0, 0x60, 0x01, 0x00]);
        // NEG V2 -> F061 0200
        assert_eq!(bytes[4..8], [0xF0, 0x61, 0x02, 0x00]);
        // ABS V3 -> F062 0300
        assert_eq!(bytes[8..12], [0xF0, 0x62, 0x03, 0x00]);
        // MIN V4, V5 -> F063 4500
        assert_eq!(bytes[12..16], [0xF0, 0x63, 0x45, 0x00]);
        // MAX V6, V7 -> F064 6700
        assert_eq!(bytes[16..20], [0xF0, 0x64, 0x67, 0x00]);
        // SGN V8 -> F065 0800
        assert_eq!(bytes[20..24], [0xF0, 0x65, 0x08, 0x00]);
    }

    #[test]
    fn test_ldai_array_indexing() {
        let source = r#"
            .org 0x200
            .equ WORMS_BASE, 0x1100
            .equ WORM_SHIFT, 5          ; 32 bytes = 2^5
            LDAI WORMS_BASE, V2, WORM_SHIFT  ; I = 0x1100 + (V2 << 5)
        "#;

        let bytes = assemble(source).unwrap();
        // LDAI 0x1100, V2, 5 -> F041 1100 2500
        assert_eq!(bytes[0..6], [0xF0, 0x41, 0x11, 0x00, 0x25, 0x00]);
    }
}
