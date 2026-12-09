use std::{
    fs,
    io::{self, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use crossterm::{
    cursor,
    execute,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use winter_utils::Deserializable;
use zkvm_isa::{execute as execute_program, FieldElement, Program};
use zkvm_stark::{
    proof_security_bits, prove_program, public_inputs_for_program,
    verify_program, Proof, MIN_CONJECTURED_SECURITY_BITS,
};

const FIELD_NAME: &str = "Winterfell f128 prime field";
const WINTERFELL_VERSION: &str = "0.13.1";
const TRACE_COLUMNS: usize = 18;
const TRANSITION_CONSTRAINTS: usize = 5;
const PUBLIC_ASSERTIONS_PER_ROW: usize = 13;
const FRI_QUERIES: usize = 32;
const FRI_BLOWUP: usize = 8;

pub fn boot() -> io::Result<()> {
    let mut out = io::stdout();
    execute!(
        out,
        Clear(ClearType::All),
        cursor::MoveTo(0, 0),
        cursor::Hide
    )?;

    let result = (|| {
        boot_banner(&mut out)?;
        sleep_ms(250);
        post(&mut out)?;
        sleep_ms(120);
        loading_bar(&mut out)?;
        ready(&mut out)?;
        cli_loop(&mut out)
    })();

    // Always restore the user's terminal, including when a command returns an error.
    execute!(out, ResetColor, cursor::Show)?;
    result
}

fn boot_banner(out: &mut io::Stdout) -> io::Result<()> {
    execute!(out, SetForegroundColor(Color::Green))?;
    execute!(out, Print("┌──────────────────────────────────────────────────────────┐\n"))?;
    execute!(out, Print("│ "))?;
    execute!(out, SetAttribute(Attribute::Bold))?;
    execute!(out, Print("AIRZK BIOS v0.1.0"))?;
    execute!(out, SetAttribute(Attribute::Reset))?;
    execute!(out, Print("                                      │\n"))?;
    execute!(out, Print("│ zkvm.host                                                │\n"))?;
    execute!(out, Print("└──────────────────────────────────────────────────────────┘\n"))?;
    execute!(out, ResetColor, Print("\n"))?;
    out.flush()
}

fn post(out: &mut io::Stdout) -> io::Result<()> {
    execute!(out, SetForegroundColor(Color::Yellow), Print("  POST / BUILD PROFILE\n"), ResetColor)?;

    let checks = [
        ("OK", "CLI runtime", "initialized"),
        ("CFG", "Winterfell", "0.13.1 backend linked"),
        ("CFG", "Field", "128-bit f128 prime field"),
        ("CFG", "AIR", "18 trace columns / 5 transition constraints"),
        ("CFG", "FRI", "32 queries / 8x blowup factor"),
        ("CFG", "Verifier policy", "minimum 95-bit conjectured security"),
        ("CFG", "Register bank", "4 registers / no dynamic RAM"),
        ("INFO", "Attestation", "trusted off-chain bridge; not an EVM STARK verifier"),
    ];

    for (level, label, detail) in checks {
        sleep_ms(55);
        let color = if level == "OK" { Color::Green } else if level == "INFO" { Color::Yellow } else { Color::Cyan };
        execute!(
            out,
            Print("  "),
            SetForegroundColor(color),
            Print(format!("[{level}] ")),
            ResetColor,
            SetForegroundColor(Color::White),
            Print(label),
            ResetColor,
            SetForegroundColor(Color::DarkGrey),
            Print(format!(" — {detail}\n")),
            ResetColor
        )?;
    }
    execute!(out, Print("\n"))?;
    out.flush()
}

fn loading_bar(out: &mut io::Stdout) -> io::Result<()> {
    execute!(
        out,
        SetForegroundColor(Color::Cyan),
        Print("  INITIALIZING AIRZK CONSOLE\n"),
        ResetColor
    )?;

    // This is a presentation progress indicator, not a claim that cryptographic
    // constraints are being compiled at runtime.
    let width = 40usize;
    let total = 20usize;
    for step in 0..=total {
        let filled = step * width / total;
        execute!(
            out,
            cursor::MoveToColumn(0),
            Clear(ClearType::CurrentLine),
            Print("  ["),
            SetForegroundColor(Color::Green),
            Print("█".repeat(filled)),
            SetForegroundColor(Color::DarkGrey),
            Print("░".repeat(width - filled)),
            ResetColor,
            Print(format!("] {:>3}% ", step * 100 / total))
        )?;
        out.flush()?;
        sleep_ms(18);
    }
    execute!(out, Print("\n\n"))?;
    Ok(())
}

fn ready(out: &mut io::Stdout) -> io::Result<()> {
    execute!(
        out,
        SetForegroundColor(Color::Green),
        SetAttribute(Attribute::Bold),
        Print("  STARK PROVER READY\n"),
        SetAttribute(Attribute::Reset),
        ResetColor,
        Print(format!("  ENGINE: Winterfell {WINTERFELL_VERSION}\n")),
        Print(format!("  FIELD: {FIELD_NAME}\n")),
        Print(format!("  AIR: {TRACE_COLUMNS} columns / {TRANSITION_CONSTRAINTS} transition constraints\n")),
        Print(format!("  ASSERTIONS: {PUBLIC_ASSERTIONS_PER_ROW} public values pinned per trace row\n")),
        Print(format!("  FRI: {FRI_QUERIES} queries / {FRI_BLOWUP}x blowup\n")),
        Print(format!("  SECURITY FLOOR: {MIN_CONJECTURED_SECURITY_BITS}-bit conjectured security\n")),
        Print("  ISA: INIT ADD SUB MUL JZ JNZ LOAD STORE\n"),
        Print("  REGS: r0 r1 r2 r3\n"),
        Print("  MEMORY: fixed register bank; no dynamic RAM\n"),
        Print("  TRUST MODEL: public-input proof; trusted off-chain attestation bridge\n\n"),
        SetForegroundColor(Color::DarkGrey),
        Print("  Type 'help' to list commands.\n\n"),
        ResetColor
    )?;
    out.flush()
}

fn cli_loop(out: &mut io::Stdout) -> io::Result<()> {
    loop {
        execute!(out, SetForegroundColor(Color::Green), Print("  airzk> "), ResetColor)?;
        out.flush()?;

        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 {
            execute!(out, Print("\n  AIRZK session closed.\n"))?;
            break;
        }

        let input = input.trim();
        if input.is_empty() {
            continue;
        }
        let mut parts = input.split_whitespace();
        let command = parts.next().unwrap_or("").to_ascii_lowercase();
        let args: Vec<&str> = parts.collect();

        let result = match command.as_str() {
            "help" | "?" => print_help(out),
            "demo" => run_demo(out).map_err(to_io_error),
            "run" => run_command(out, &args).map_err(to_io_error),
            "prove" => prove_command(out, &args).map_err(to_io_error),
            "verify" => verify_command(out, &args).map_err(to_io_error),
            "air" => print_air(out),
            "bench" => run_benchmark(out).map_err(to_io_error),
            "clear" => execute!(out, Clear(ClearType::All), cursor::MoveTo(0, 0)),
            "quit" | "exit" | "q" => {
                execute!(out, Print("\n  AIRZK powered off.\n\n"))?;
                break;
            }
            _ => {
                execute!(out, Print(format!("\n  Unknown command: {command}\n  Type 'help'.\n\n")))
            }
        };

        if let Err(error) = result {
            execute!(
                out,
                SetForegroundColor(Color::Red),
                Print(format!("\n  command failed: {error}\n\n")),
                ResetColor
            )?;
        }
    }
    Ok(())
}

fn print_help(out: &mut io::Stdout) -> io::Result<()> {
    execute!(
        out,
        Print("\n  COMMANDS\n"),
        Print("    demo                         real prove / verify / tamper demo\n"),
        Print("    run <program.zkasm>          execute a program and show its result\n"),
        Print("    prove <program.zkasm> [out]  generate and save a STARK proof\n"),
        Print("    verify <program.zkasm> <proof>  independently verify a proof\n"),
        Print("    air                          show the AIR profile and trace layout\n"),
        Print("    bench                        measure one local prove + verify run\n"),
        Print("    clear                        clear the terminal\n"),
        Print("    help                         show this help\n"),
        Print("    quit                         exit AIRZK\n\n")
    )
}

fn run_command(out: &mut io::Stdout, args: &[&str]) -> Result<(), String> {
    let path = required_arg(args, 0, "usage: run <program.zkasm>")?;
    let program = read_program(path)?;
    let started = Instant::now();
    let trace = execute_program(&program);
    writeln!(out, "\n  PROGRAM: {path}").map_err(io_error)?;
    writeln!(out, "  STATIC INSTRUCTIONS: {}", program.instructions.len()).map_err(io_error)?;
    writeln!(out, "  EXECUTION ROWS: {}", trace.rows.len()).map_err(io_error)?;
    writeln!(out, "  RESULT: {}", trace.result).map_err(io_error)?;
    writeln!(out, "  ELAPSED: {:.3} ms\n", started.elapsed().as_secs_f64() * 1000.0).map_err(io_error)?;
    Ok(())
}

fn prove_command(out: &mut io::Stdout, args: &[&str]) -> Result<(), String> {
    let path = required_arg(args, 0, "usage: prove <program.zkasm> [out.proof]")?;
    let output = args.get(1).copied().unwrap_or_else(|| {
        // The returned value is only used while this call is active.
        ""
    });
    let default_output;
    let output = if output.is_empty() {
        default_output = format!("{path}.proof");
        default_output.as_str()
    } else {
        output
    };

    let program = read_program(path)?;
    let started = Instant::now();
    let (proof, public_inputs) = prove_program(&program)?;
    let elapsed = started.elapsed();
    let bytes = proof.to_bytes();
    fs::write(output, &bytes).map_err(|e| format!("writing {output}: {e}"))?;

    writeln!(out, "\n  PROOF GENERATED").map_err(io_error)?;
    writeln!(out, "  FILE: {output}").map_err(io_error)?;
    writeln!(out, "  SIZE: {} bytes", bytes.len()).map_err(io_error)?;
    writeln!(out, "  RESULT: {}", public_inputs.result).map_err(io_error)?;
    writeln!(out, "  PROVER TIME: {:.3} ms", elapsed.as_secs_f64() * 1000.0).map_err(io_error)?;
    writeln!(out, "  SECURITY ESTIMATE: {} bits (conjectured)", proof_security_bits(&proof)).map_err(io_error)?;
    writeln!(out, "  NOTE: proof generated; run 'verify' for independent acceptance.\n").map_err(io_error)?;
    Ok(())
}

fn verify_command(out: &mut io::Stdout, args: &[&str]) -> Result<(), String> {
    let path = required_arg(args, 0, "usage: verify <program.zkasm> <proof>")?;
    let proof_path = required_arg(args, 1, "usage: verify <program.zkasm> <proof>")?;
    let program = read_program(path)?;
    let bytes = fs::read(proof_path).map_err(|e| format!("reading {proof_path}: {e}"))?;
    let proof = Proof::read_from_bytes(&bytes).map_err(|e| format!("decoding proof: {e}"))?;
    let public_inputs = public_inputs_for_program(&program.padded());

    let started = Instant::now();
    verify_program(proof, public_inputs).map_err(|e| format!("verification rejected: {e}"))?;
    writeln!(out, "\n  [ACCEPTED] Proof verifies against {path}").map_err(io_error)?;
    writeln!(out, "  VERIFIER TIME: {:.3} ms\n", started.elapsed().as_secs_f64() * 1000.0).map_err(io_error)?;
    Ok(())
}

pub fn run_demo(out: &mut io::Stdout) -> Result<(), String> {
    let program = Program::parse(
        "INIT 5\nADD 3\nMUL 2\nSUB 4\nSTORE r0\nLOAD r0\n",
    )?;
    let interpreted = execute_program(&program);

    writeln!(out, "\n  AIRZK / LIVE STARK DEMONSTRATION").map_err(io_error)?;
    writeln!(out, "  Program: INIT 5; ADD 3; MUL 2; SUB 4; STORE r0; LOAD r0").map_err(io_error)?;
    writeln!(out, "  [1/6] Interpreter result: {}", interpreted.result).map_err(io_error)?;

    let prove_started = Instant::now();
    let (proof, public_inputs) = prove_program(&program)?;
    let prove_elapsed = prove_started.elapsed();
    let proof_bytes = proof.to_bytes();
    writeln!(out, "  [2/6] STARK proof generated: {} bytes in {:.3} ms",
        proof_bytes.len(), prove_elapsed.as_secs_f64() * 1000.0).map_err(io_error)?;
    writeln!(out, "        Conjectured security estimate: {} bits", proof_security_bits(&proof)).map_err(io_error)?;

    let verify_started = Instant::now();
    verify_program(proof.clone(), public_inputs.clone())
        .map_err(|e| format!("valid proof unexpectedly rejected: {e}"))?;
    writeln!(out, "  [3/6] Independent verification: ACCEPTED ({:.3} ms)",
        verify_started.elapsed().as_secs_f64() * 1000.0).map_err(io_error)?;

    let mut bad_result = public_inputs.clone();
    bad_result.result += zkvm_isa::BaseElement::ONE;
    match verify_program(proof.clone(), bad_result) {
        Ok(()) => return Err("tampered result was accepted".into()),
        Err(_) => writeln!(out, "  [4/6] Tampered public result: REJECTED").map_err(io_error)?,
    }

    let mut bad_program = public_inputs.clone();
    bad_program.program[0].s_add = zkvm_isa::BaseElement::ZERO;
    bad_program.program[0].s_sub = zkvm_isa::BaseElement::ONE;
    match verify_program(proof, bad_program) {
        Ok(()) => return Err("tampered program was accepted".into()),
        Err(_) => writeln!(out, "  [5/6] Tampered program selectors: REJECTED").map_err(io_error)?,
    }

    writeln!(out, "  [6/6] On-chain attestation: NOT SUBMITTED").map_err(io_error)?;
    writeln!(out, "        The current contract uses a trusted off-chain attester bridge;").map_err(io_error)?;
    writeln!(out, "        this local demo does not claim EVM-native STARK verification.\n").map_err(io_error)?;
    Ok(())
}

fn print_air(out: &mut io::Stdout) -> io::Result<()> {
    execute!(
        out,
        Print("\n  AIR PROFILE\n"),
        Print("  ────────────────────────────────────────────────────────\n"),
        Print(format!("  Trace width:                 {TRACE_COLUMNS} columns\n")),
        Print(format!("  Transition constraints:      {TRANSITION_CONSTRAINTS}\n")),
        Print(format!("  Public assertions per row:   {PUBLIC_ASSERTIONS_PER_ROW}\n")),
        Print("  Boundary assertions:         accumulator endpoints + 4 register starts\n"),
        Print("  Columns:\n"),
        Print("    0       accumulator\n"),
        Print("    1..7    opcode selectors (ADD/SUB/MUL/JZ/JNZ/LOAD/STORE)\n"),
        Print("    8       immediate / operand\n"),
        Print("    9       active-row flag\n"),
        Print("    10..13  one-hot register selectors\n"),
        Print("    14..17  register values (r0..r3)\n"),
        Print("  Field:                     Winterfell f128 prime field\n"),
        Print("  Security acceptance:       minimum 95-bit conjectured security\n"),
        Print("  ────────────────────────────────────────────────────────\n\n")
    )
}

fn run_benchmark(out: &mut io::Stdout) -> Result<(), String> {
    let program = Program::parse("INIT 5\nADD 3\nMUL 2\nSUB 4\n")?;
    let prove_started = Instant::now();
    let (proof, public_inputs) = prove_program(&program)?;
    let prove_time = prove_started.elapsed();
    let verify_started = Instant::now();
    verify_program(proof.clone(), public_inputs).map_err(|e| e.to_string())?;
    let verify_time = verify_started.elapsed();

    writeln!(out, "\n  LOCAL MEASUREMENT (one sample; not a benchmark suite)").map_err(io_error)?;
    writeln!(out, "  Prove:    {:.3} ms", prove_time.as_secs_f64() * 1000.0).map_err(io_error)?;
    writeln!(out, "  Verify:   {:.3} ms", verify_time.as_secs_f64() * 1000.0).map_err(io_error)?;
    writeln!(out, "  Proof:    {} bytes", proof.to_bytes().len()).map_err(io_error)?;
    writeln!(out, "  Security: {} bits (conjectured)\n", proof_security_bits(&proof)).map_err(io_error)?;
    Ok(())
}

fn read_program(path: &str) -> Result<Program, String> {
    if !Path::new(path).is_file() {
        return Err(format!("program file not found: {path}"));
    }
    let source = fs::read_to_string(path).map_err(|e| format!("reading {path}: {e}"))?;
    Program::parse(&source)
}

fn required_arg<'a>(args: &'a [&str], index: usize, usage: &str) -> Result<&'a str, String> {
    args.get(index).copied().ok_or_else(|| usage.to_string())
}

fn io_error(error: io::Error) -> String {
    error.to_string()
}

fn to_io_error(error: String) -> io::Error {
    io::Error::new(io::ErrorKind::Other, error)
}

fn sleep_ms(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
