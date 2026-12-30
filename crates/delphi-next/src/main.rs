use std::io::{IsTerminal, Write};

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Typed by hand, `mcp` falls through to the command table, which says that a host starts it.
    if argv.first().map(String::as_str) == Some("mcp") && argv.len() == 1 && !std::io::stdin().is_terminal() {
        std::process::exit(delphi_next::mcp::serve());
    }
    // Sessions opened under Delphi 0.7 go on calling its hooks, `mcp --hook <event> --host <name>`, until they are reloaded. An error
    // here makes the host refuse every command of such a session, so the answer is success and no words.
    if argv.len() > 1 && argv[0] == "mcp" && argv[1] == "--hook" {
        return;
    }
    delphi_next::wait::enable();
    let (out, err, code) = delphi_next::cli::run(&argv);
    let _ = std::io::stdout().write_all(out.as_bytes());
    let _ = std::io::stderr().write_all(err.as_bytes());
    std::process::exit(code);
}
