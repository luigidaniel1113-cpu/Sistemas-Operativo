use simulador_gestor_procesos::core::scheduler::Algorithm;
use simulador_gestor_procesos::simulator::Simulator;
use simulador_gestor_procesos::ui::cli;

/// Interpreta el algoritmo indicado en la línea de comandos.
/// Uso: simulador [fcfs | sjf | srt | prio | rr [quantum]] | --demo | --demo-algoritmos
fn parse_algorithm(args: &[String]) -> Algorithm {
    let first = args.first().map(|s| s.to_lowercase());
    match first.as_deref() {
        Some("fcfs") => Algorithm::Fcfs,
        Some("sjf") => Algorithm::Sjf,
        Some("srt") => Algorithm::Srt,
        Some("prio") | Some("prioridad") => Algorithm::Priority,
        Some("rr") => {
            let quantum = args
                .get(1)
                .and_then(|q| q.parse::<u64>().ok())
                .filter(|q| *q > 0)
                .unwrap_or(4);
            Algorithm::RoundRobin { quantum }
        }
        _ => Algorithm::RoundRobin { quantum: 4 },
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--demo-algoritmos") {
        cli::run_demo_algorithms();
        return;
    }

    if args.iter().any(|a| a == "--demo") {
        cli::run_demo();
        return;
    }

    cli::print_banner();
    // Si no se indicó un algoritmo en la línea de comandos, se pregunta al iniciar.
    let algorithm = if args.is_empty() {
        cli::choose_algorithm_at_start()
    } else {
        parse_algorithm(&args)
    };
    let mut sim = Simulator::new(algorithm);
    cli::run_menu(&mut sim);
}
