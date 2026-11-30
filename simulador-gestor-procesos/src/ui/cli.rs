//! Interfaz de línea de comandos: menú interactivo y demostración automática.

use crate::core::process::ExitReason;
use crate::core::resource::{TOTAL_CPU_CORES, TOTAL_MEMORY_MB};
use crate::core::scheduler::Algorithm;
use crate::simulator::Simulator;
use crate::ui::logger::{format_ts, Event};
use std::io::{self, Write};
use std::str::FromStr;

// ----------------------------------------------------------------------
// Entrada
// ----------------------------------------------------------------------

/// Muestra una etiqueta y lee una línea. Devuelve None al llegar a fin de entrada (EOF).
fn read_input(label: &str) -> Option<String> {
    print!("{}", label);
    io::stdout().flush().ok()?;
    let mut buffer = String::new();
    match io::stdin().read_line(&mut buffer) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(buffer.trim().to_string()),
    }
}

fn read_number<T: FromStr>(label: &str) -> Option<T> {
    let text = read_input(label)?;
    match text.parse::<T>() {
        Ok(value) => Some(value),
        Err(_) => {
            println!("[ERROR] Valor numérico no válido: '{}'", text);
            None
        }
    }
}

// ----------------------------------------------------------------------
// Salida
// ----------------------------------------------------------------------

pub fn print_banner() {
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║        SIMULADOR DE GESTOR DE PROCESOS - Sistemas Operativos ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
}

pub fn print_menu() {
    println!();
    println!("  [1] Crear proceso");
    println!("  [2] Listar procesos y cola de listos");
    println!("  [3] Terminar proceso (kill)");
    println!("  [4] Ver recursos (CPU y memoria)");
    println!("  [5] Ver registro de eventos (log)");
    println!("  [6] Cambiar algoritmo de planificación");
    println!("  [7] Avanzar la simulación N ms");
    println!("  [8] Ejecutar hasta terminar (Gantt y métricas)");
    println!("  [9] Bloquear el proceso en ejecución (solicita E/S)");
    println!(" [10] Despertar un proceso (termina su E/S)");
    println!(" [11] Suspender un proceso (SIGSTOP)");
    println!(" [12] Reanudar un proceso suspendido (SIGCONT)");
    println!("  [m] Mostrar este menú        [0] Salir");
}

pub fn print_processes(sim: &Simulator) {
    let line = "─".repeat(100);
    println!("{}", line);
    println!(
        "{:>4} │ {:<12} │ {:<11} │ {:>4} │ {:>10} │ {:>10} │ {}",
        "PID", "Nombre", "Estado", "Prio", "Ráfaga", "Restante", "Recursos asignados"
    );
    println!("{}", line);
    for p in sim.all_processes() {
        println!(
            "{:>4} │ {:<12} │ {:<11} │ {:>4} │ {:>7} ms │ {:>7} ms │ {}",
            p.pid,
            p.name,
            p.state,
            p.priority,
            p.burst_ms,
            p.remaining_ms,
            p.resources_label()
        );
    }
    println!("{}", line);
    let queue: Vec<String> = sim
        .scheduler
        .queue()
        .iter()
        .map(|p| format!("[{}] {} ({} ms)", p.pid, p.name, p.remaining_ms))
        .collect();
    if queue.is_empty() {
        println!("Cola de listos: (vacía)");
    } else {
        println!("Cola de listos: {}", queue.join(" → "));
    }
    if !sim.finished().is_empty() {
        println!("Causas de terminación:");
        for p in sim.finished() {
            let cause = match &p.exit_reason {
                Some(reason) => reason.to_string(),
                None => "-".to_string(),
            };
            println!("  [{}] {} → {}", p.pid, p.name, cause);
        }
    }
    println!(
        "Algoritmo: {} │ Reloj simulado: {} ms",
        sim.scheduler.algorithm, sim.clock_ms
    );
}

pub fn print_resources(sim: &Simulator) {
    println!("┌───────────────────── RECURSOS DEL SISTEMA ─────────────────────┐");
    println!(
        "│ CPU:     {} de {} núcleo(s) libre(s)",
        sim.resources.cpu_cores_free, TOTAL_CPU_CORES
    );
    println!(
        "│ Memoria: {} MB libres de {} MB ({} MB en uso)",
        sim.resources.memory_free_mb,
        TOTAL_MEMORY_MB,
        sim.resources.memory_used_mb()
    );
    println!("└─────────────────────────────────────────────────────────────────┘");
}

pub fn print_log(sim: &mut Simulator) {
    let events: Vec<Event> = sim.logger.history().to_vec();
    println!(
        "{:<12} │ {:>4} │ {:<14} │ {}",
        "Tiempo", "PID", "Proceso", "Evento"
    );
    println!("{}", "─".repeat(80));
    for e in events {
        let pid = match e.pid {
            Some(p) => p.to_string(),
            None => "-".to_string(),
        };
        println!(
            "{:<12} │ {:>4} │ {:<14} │ {}",
            format_ts(e.ts_ms),
            pid,
            e.name,
            e.action
        );
    }
}

pub fn print_gantt(sim: &Simulator) {
    println!("Diagrama de Gantt (tramos de ejecución):");
    for s in sim.gantt() {
        println!(
            "  [{:>5} - {:>5} ms]  PID {:<3} {}",
            s.start_ms, s.end_ms, s.pid, s.name
        );
    }
}

pub fn print_stats(sim: &Simulator) {
    let stats = sim.stats();
    println!("Métricas ({} proceso(s) terminados normalmente):", stats.finished);
    println!("  Tiempo de espera promedio    : {:.2} ms", stats.avg_waiting_ms);
    println!("  Tiempo de retorno promedio   : {:.2} ms", stats.avg_turnaround_ms);
    println!("  Tiempo de respuesta promedio : {:.2} ms", stats.avg_response_ms);
}

// ----------------------------------------------------------------------
// Acciones del menú
// ----------------------------------------------------------------------

fn create_process_prompt(sim: &mut Simulator) {
    let name = match read_input("Nombre del proceso: ") {
        Some(n) => n,
        None => return,
    };
    let priority: u8 = match read_number("Prioridad (0 = más alta, 9 = más baja): ") {
        Some(v) => v,
        None => return,
    };
    let burst: u64 = match read_number("Ráfaga de CPU en ms: ") {
        Some(v) => v,
        None => return,
    };
    let mem: u32 = match read_number("Memoria en MB: ") {
        Some(v) => v,
        None => return,
    };
    match sim.create_process(&name, priority, burst, mem) {
        Ok(pid) => println!("[OK] Proceso creado: PID={} estado=Listo memoria={} MB", pid, mem),
        Err(e) => println!("[ERROR] {}", e),
    }
}

fn kill_prompt(sim: &mut Simulator) {
    let pid: u32 = match read_number("PID a terminar: ") {
        Some(v) => v,
        None => return,
    };
    println!("  Causa: 1) Usuario   2) Error (falla simulada)   3) Interbloqueo");
    let reason = match read_input("Causa de terminación [1]: ") {
        Some(option) => match option.as_str() {
            "" | "1" => ExitReason::UserKill,
            "2" => ExitReason::Error("falla simulada".to_string()),
            "3" => ExitReason::Deadlock,
            _ => {
                println!("[ERROR] Causa de terminación no válida");
                return;
            }
        },
        None => return,
    };
    match sim.terminate_process(pid, reason) {
        Ok(()) => println!("[OK] Proceso {} terminado y recursos liberados", pid),
        Err(e) => println!("[ERROR] {}", e),
    }
}

fn suspend_prompt(sim: &mut Simulator) {
    let pid: u32 = match read_number("PID a suspender: ") {
        Some(v) => v,
        None => return,
    };
    match sim.suspend_process(pid) {
        Ok(()) => println!("[OK] PID {} suspendido (no competirá por la CPU)", pid),
        Err(e) => println!("[ERROR] {}", e),
    }
}

fn resume_prompt(sim: &mut Simulator) {
    let pid: u32 = match read_number("PID a reanudar: ") {
        Some(v) => v,
        None => return,
    };
    match sim.resume_process(pid) {
        Ok(()) => println!("[OK] PID {} reanudado y devuelto a la cola de listos", pid),
        Err(e) => println!("[ERROR] {}", e),
    }
}

/// Pregunta el algoritmo de planificación. Enter = Round Robin con quantum de 4 ms.
fn read_algorithm() -> Option<Algorithm> {
    println!("  1) FCFS   2) SJF   3) SRT   4) Round Robin   5) Prioridades");
    let option = read_input("Algoritmo (Enter = Round Robin, quantum 4 ms): ")?;
    match option.as_str() {
        "" => Some(Algorithm::RoundRobin { quantum: 4 }),
        "1" => Some(Algorithm::Fcfs),
        "2" => Some(Algorithm::Sjf),
        "3" => Some(Algorithm::Srt),
        "4" => {
            let quantum: u64 = match read_number("Quantum en ms: ") {
                Some(q) if q > 0 => q,
                _ => {
                    println!("[ERROR] El quantum debe ser un entero mayor que 0");
                    return None;
                }
            };
            Some(Algorithm::RoundRobin { quantum })
        }
        "5" => Some(Algorithm::Priority),
        _ => {
            println!("[ERROR] Opción de algoritmo no válida");
            None
        }
    }
}

/// Selección del algoritmo al iniciar el simulador (requisito del proyecto).
pub fn choose_algorithm_at_start() -> Algorithm {
    println!("\nSelecciona el algoritmo de planificación inicial:");
    match read_algorithm() {
        Some(algorithm) => algorithm,
        None => {
            println!("Se usará Round Robin con quantum de 4 ms.");
            Algorithm::RoundRobin { quantum: 4 }
        }
    }
}

fn change_algorithm_prompt(sim: &mut Simulator) {
    if let Some(algorithm) = read_algorithm() {
        sim.set_algorithm(algorithm);
        println!("[OK] Algoritmo activo: {}", algorithm);
    }
}

fn advance_prompt(sim: &mut Simulator) {
    let ms: u64 = match read_number("Milisegundos a avanzar: ") {
        Some(v) => v,
        None => return,
    };
    sim.advance(ms);
    println!("[OK] Reloj simulado: {} ms", sim.clock_ms);
    print_processes(sim);
}

fn run_all(sim: &mut Simulator) {
    let elapsed = sim.run_until_idle(1_000_000);
    println!("[OK] Se avanzaron {} ms. Reloj simulado: {} ms", elapsed, sim.clock_ms);
    print_gantt(sim);
    print_stats(sim);
}

fn block_prompt(sim: &mut Simulator) {
    match sim.block_running() {
        Ok(pid) => println!("[OK] PID {} pasó a Esperando (solicitud de E/S)", pid),
        Err(e) => println!("[ERROR] {}", e),
    }
}

fn wake_prompt(sim: &mut Simulator) {
    let pid: u32 = match read_number("PID a despertar: ") {
        Some(v) => v,
        None => return,
    };
    match sim.wake(pid) {
        Ok(()) => println!("[OK] PID {} terminó su E/S y pasó a Listo", pid),
        Err(e) => println!("[ERROR] {}", e),
    }
}

/// Bucle principal del menú interactivo.
pub fn run_menu(sim: &mut Simulator) {
    print_menu();
    loop {
        let line = match read_input("\n> ") {
            Some(l) => l,
            None => break,
        };
        match line.as_str() {
            "1" => create_process_prompt(sim),
            "2" => print_processes(sim),
            "3" => kill_prompt(sim),
            "4" => print_resources(sim),
            "5" => print_log(sim),
            "6" => change_algorithm_prompt(sim),
            "7" => advance_prompt(sim),
            "8" => run_all(sim),
            "9" => block_prompt(sim),
            "10" => wake_prompt(sim),
            "11" => suspend_prompt(sim),
            "12" => resume_prompt(sim),
            "m" | "M" => print_menu(),
            "0" => {
                println!("Saliendo del simulador...");
                break;
            }
            "" => {}
            _ => println!("[ERROR] Opción no válida. Escribe 'm' para ver el menú."),
        }
    }
}

// ----------------------------------------------------------------------
// Demostración automática (útil para las capturas de pantalla)
// ----------------------------------------------------------------------

/// Ejecuta un escenario completo sin intervención del usuario.
pub fn run_demo() {
    print_banner();
    let mut sim = Simulator::new(Algorithm::RoundRobin { quantum: 4 });

    println!("\n>>> 1. Creación de procesos (Round Robin, quantum = 4 ms)");
    let procesos: [(&str, u8, u64, u32); 3] = [
        ("bash", 1, 12, 256),
        ("gcc", 2, 24, 512),
        ("chrome", 3, 8, 1024),
    ];
    let mut pids: Vec<u32> = Vec::new();
    for (nombre, prioridad, rafaga, memoria) in procesos {
        match sim.create_process(nombre, prioridad, rafaga, memoria) {
            Ok(pid) => {
                println!("[OK] {} creado con PID={}", nombre, pid);
                pids.push(pid);
            }
            Err(e) => println!("[ERROR] {}", e),
        }
    }
    print_processes(&sim);
    print_resources(&sim);

    println!("\n>>> 2. Intento de crear un proceso que excede la memoria disponible");
    match sim.create_process("monstruo", 0, 5, 4000) {
        Ok(pid) => println!("[OK] Creado PID={}", pid),
        Err(e) => println!("[ERROR] {}", e),
    }

    println!("\n>>> 3. Avanzar la simulación 6 ms (el quantum expira y hay cambio de contexto)");
    sim.advance(6);
    print_processes(&sim);

    println!("\n>>> 4. El proceso en ejecución solicita E/S y luego la termina");
    match sim.block_running() {
        Ok(pid) => {
            println!("[OK] PID {} pasó a Esperando", pid);
            print_processes(&sim);
            sim.advance(3);
            match sim.wake(pid) {
                Ok(()) => println!("[OK] PID {} terminó su E/S y volvió a Listo", pid),
                Err(e) => println!("[ERROR] {}", e),
            }
        }
        Err(e) => println!("[ERROR] {}", e),
    }

    println!("\n>>> 5. Terminar un proceso desde el usuario (kill)");
    if let Some(&pid) = pids.get(2) {
        match sim.terminate_process(pid, ExitReason::UserKill) {
            Ok(()) => println!("[OK] PID {} terminado; su memoria fue liberada", pid),
            Err(e) => println!("[ERROR] {}", e),
        }
    }
    print_resources(&sim);

    println!("\n>>> 6. Cambio de algoritmo a SJF y ejecución hasta terminar");
    sim.set_algorithm(Algorithm::Sjf);
    let elapsed = sim.run_until_idle(10_000);
    println!("[OK] Se avanzaron {} ms. Reloj simulado: {} ms", elapsed, sim.clock_ms);
    print_processes(&sim);
    print_gantt(&sim);
    print_stats(&sim);

    println!("\n>>> 7. Registro de eventos");
    print_log(&mut sim);

    println!("\n>>> 8. Suspender y reanudar procesos (algoritmo FCFS)");
    sim.set_algorithm(Algorithm::Fcfs);
    let editor = sim.create_process("editor", 2, 20, 128);
    let respaldo = sim.create_process("respaldo", 3, 10, 64);
    sim.advance(2);
    println!("El editor lleva 2 ms en la CPU y el respaldo espera en la cola de listos:");
    print_processes(&sim);
    if let (Ok(editor_pid), Ok(respaldo_pid)) = (&editor, &respaldo) {
        match sim.suspend_process(*editor_pid) {
            Ok(()) => println!("[OK] PID {} (en ejecución) suspendido; la CPU quedó libre", editor_pid),
            Err(e) => println!("[ERROR] {}", e),
        }
        match sim.suspend_process(*respaldo_pid) {
            Ok(()) => println!("[OK] PID {} (listo) suspendido", respaldo_pid),
            Err(e) => println!("[ERROR] {}", e),
        }
        sim.advance(3);
        println!("Tras 3 ms con ambos suspendidos la CPU permanece ociosa:");
        print_processes(&sim);
        for pid in [*editor_pid, *respaldo_pid] {
            match sim.resume_process(pid) {
                Ok(()) => println!("[OK] PID {} reanudado y devuelto a la cola de listos", pid),
                Err(e) => println!("[ERROR] {}", e),
            }
        }
        sim.advance(2);
        print_processes(&sim);
    }

    println!("\n>>> 9. Causas de terminación: usuario, error e interbloqueo");
    let demonio = sim.create_process("demonio", 1, 50, 32);
    if let (Ok(editor_pid), Ok(respaldo_pid), Ok(demonio_pid)) = (&editor, &respaldo, &demonio) {
        let causas = [
            (*editor_pid, ExitReason::Error("violación de segmento simulada".to_string())),
            (*respaldo_pid, ExitReason::Deadlock),
            (*demonio_pid, ExitReason::UserKill),
        ];
        for (pid, causa) in causas {
            match sim.terminate_process(pid, causa) {
                Ok(()) => println!("[OK] PID {} terminado", pid),
                Err(e) => println!("[ERROR] {}", e),
            }
        }
    }
    print_processes(&sim);
    print_resources(&sim);
}

/// Compara los cinco algoritmos con la misma carga de trabajo (útil para las capturas).
pub fn run_demo_algorithms() {
    print_banner();
    println!("\nCarga de trabajo (la misma para todos los algoritmos):");
    let carga: [(&str, u8, u64, u64); 4] = [
        ("bash", 2, 8, 0),
        ("gcc", 1, 4, 1),
        ("chrome", 3, 9, 2),
        ("editor", 0, 5, 3),
    ];
    println!("{:<8} {:>5} {:>8} {:>8}", "Proceso", "Prio", "Ráfaga", "Llegada");
    for (nombre, prioridad, rafaga, llegada) in carga {
        println!("{:<8} {:>5} {:>5} ms {:>5} ms", nombre, prioridad, rafaga, llegada);
    }

    let algoritmos: [Algorithm; 5] = [
        Algorithm::Fcfs,
        Algorithm::Sjf,
        Algorithm::Srt,
        Algorithm::RoundRobin { quantum: 4 },
        Algorithm::Priority,
    ];
    let mut resumen: Vec<(String, f64, f64, f64)> = Vec::new();
    for algoritmo in algoritmos {
        println!("\n>>> Algoritmo: {}", algoritmo);
        let mut sim = Simulator::new(algoritmo);
        for (nombre, prioridad, rafaga, llegada) in carga {
            if let Err(e) = sim.create_process_at(nombre, prioridad, rafaga, 64, llegada) {
                println!("[ERROR] {}", e);
            }
        }
        sim.run_until_idle(10_000);
        print_gantt(&sim);
        print_stats(&sim);
        let stats = sim.stats();
        resumen.push((
            algoritmo.to_string(),
            stats.avg_waiting_ms,
            stats.avg_turnaround_ms,
            stats.avg_response_ms,
        ));
    }

    println!("\n>>> Comparación final");
    println!(
        "{:<30} {:>10} {:>10} {:>10}",
        "Algoritmo", "Espera", "Retorno", "Respuesta"
    );
    for (nombre, espera, retorno, respuesta) in resumen {
        println!(
            "{:<30} {:>7.2} ms {:>7.2} ms {:>7.2} ms",
            nombre, espera, retorno, respuesta
        );
    }
}
