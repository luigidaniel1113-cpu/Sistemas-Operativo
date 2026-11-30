# Simulador de Gestor de Procesos

Simulador en Rust de un gestor de procesos de sistema operativo: PCB, estados, planificación de CPU (FCFS, SJF, SRT, Round Robin y Prioridades), recursos limitados (CPU y memoria), suspensión y terminación de procesos, y comunicación y sincronización entre procesos (IPC) con interfaz de línea de comandos.

## Información del curso

| Campo | Detalle |
|---|---|
| **Materia** | Sistemas Operativos |
| **Institución** | Universidad Autónoma de Tamaulipas, Facultad de Ingeniería Tampico |
| **Semestre** | 2026-3 (sexto semestre) |
| **Profesor** | Dante Adolfo Muñoz Quintero |
| **Integrantes del equipo** | Luis Daniel Echeverría Delgado (matrícula 2243330326) |

<!-- Agrega aquí a los demás integrantes del equipo, uno por renglón en la tabla. -->

## Características

- **PCB y estados:** PID único, estado, prioridad y lista de recursos asignados. Estados Nuevo, Listo, Ejecutando, Esperando, Suspendido y Terminado, con transiciones validadas.
- **Operaciones sobre procesos:** crear, suspender, reanudar y terminar (de forma normal o forzada, registrando la causa: normal, usuario, error o interbloqueo).
- **Planificación de CPU:** FCFS, SJF, SRT (apropiativo), Round Robin con quantum configurable y Prioridades. El algoritmo se puede cambiar en tiempo de ejecución.
- **Recursos limitados:** 1 núcleo de CPU y 4096 MB de memoria, con solicitud, liberación y detección de conflictos.
- **IPC:** canal de mensajes (`mpsc`) y semáforos contadores (`Mutex` + `Condvar`), con el problema Productor–Consumidor como ejemplo.
- **Métricas:** diagrama de Gantt y tiempos promedio de espera, retorno y respuesta.
- **Registro de eventos:** logger desacoplado del núcleo mediante un canal; registra cambios de estado y asignación y liberación de recursos.
- **Sin dependencias externas:** solo la biblioteca estándar de Rust.

## Requisitos

- [Rust](https://www.rust-lang.org/tools/install) estable (edición 2021). Se instala con `rustup`.

## Uso

```bash
# Menú interactivo (al iniciar pregunta qué algoritmo de planificación usar)
cargo run

# Indicar el algoritmo inicial directamente
cargo run -- fcfs
cargo run -- sjf
cargo run -- srt
cargo run -- prio
cargo run -- rr 6          # Round Robin con quantum de 6 ms

# Demostración automática (útil para las capturas de pantalla)
cargo run -- --demo

# Compara los cinco algoritmos con la misma carga de trabajo
cargo run -- --demo-algoritmos

# Ejemplos
cargo run --example productor_consumidor
cargo run --example mensajes_entre_procesos
cargo run --example round_robin_demo

# Pruebas y benchmark
cargo test
cargo bench
```

## Menú interactivo

| Opción | Acción |
|---|---|
| 1 | Crear proceso (nombre, prioridad, ráfaga, memoria) |
| 2 | Listar procesos y cola de listos |
| 3 | Terminar proceso (`kill`), eligiendo la causa: usuario, error o interbloqueo |
| 4 | Ver recursos (CPU y memoria) |
| 5 | Ver registro de eventos |
| 6 | Cambiar algoritmo de planificación |
| 7 | Avanzar la simulación N ms |
| 8 | Ejecutar hasta terminar (Gantt y métricas) |
| 9 | Bloquear el proceso en ejecución (solicitud de E/S) |
| 10 | Despertar un proceso (fin de E/S) |
| 11 | Suspender un proceso (equivalente a `SIGSTOP`) |
| 12 | Reanudar un proceso suspendido (equivalente a `SIGCONT`) |

## Estructura del repositorio

```
simulador-gestor-procesos/
├── README.md
├── Cargo.toml
├── .gitignore
├── LICENSE
├── src/
│   ├── main.rs            # punto de entrada
│   ├── lib.rs             # reexporta los módulos
│   ├── simulator.rs       # motor de simulación (reloj, despacho, recursos)
│   ├── core/
│   │   ├── process.rs     # PCB, estados y PID
│   │   ├── scheduler.rs   # FCFS, SJF, SRT, RR, Prioridades
│   │   └── resource.rs    # CPU y memoria
│   ├── ipc/
│   │   ├── channel.rs     # mensajes (mpsc)
│   │   └── semaphore.rs   # semáforos (Mutex + Condvar)
│   └── ui/
│       ├── cli.rs         # menú y demostración
│       └── logger.rs      # registro de eventos
├── tests/                 # pruebas de integración
├── examples/              # productor_consumidor, mensajes_entre_procesos, round_robin_demo
├── benches/               # scheduler_bench.rs (cargo bench)
├── docs/                  # entregable_final.pdf y diagrama_estados.png
├── capturas/              # capturas de pantalla del simulador
└── .github/workflows/     # integración continua (cargo build y cargo test)
```

## Algoritmos de planificación

| Algoritmo | Tipo | Criterio |
|---|---|---|
| FCFS | No apropiativo | Orden de llegada |
| SJF | No apropiativo | Menor tiempo de CPU restante |
| SRT | Apropiativo | Menor tiempo restante; expropia al llegar un proceso más corto |
| Round Robin | Apropiativo | Turnos de duración fija (quantum) |
| Prioridades | No apropiativo | Número de prioridad menor primero (0 = más alta) |

Las pruebas reproducen los ejemplos vistos en clase: FCFS (espera promedio 17 ms), SJF (7 ms), SRT (6.5 ms) y Round Robin con quantum de 4 ms.

## Cumplimiento de los requisitos del proyecto

| Requisito | Dónde se cumple |
|---|---|
| Crear, suspender, reanudar y terminar procesos | `Simulator::create_process`, `suspend_process`, `resume_process`, `terminate_process`; menú 1, 3, 11 y 12 |
| PCB con PID único, estado, prioridad y lista de recursos asignados | `core/process.rs`: `Pcb` (campos `pid`, `state`, `priority` y `resources`) |
| Recursos limitados (1 CPU, 4 GB) con solicitud, liberación y detección de conflictos | `core/resource.rs`: `ResourcePool::request` / `release` |
| Al menos dos algoritmos de planificación y selección al iniciar | `core/scheduler.rs`: FCFS, SJF, SRT, Round Robin (quantum configurable) y Prioridades; `cargo run` pregunta el algoritmo al iniciar |
| Comunicación entre procesos (mensajes o memoria compartida) | `ipc/channel.rs` (ejemplo `mensajes_entre_procesos`) y buffer compartido del ejemplo `productor_consumidor` |
| Sincronización (semáforos o mutex) | `ipc/semaphore.rs` y `Mutex` en el ejemplo `productor_consumidor` |
| Caso de uso demostrativo (productor–consumidor) | `examples/productor_consumidor.rs` |
| Terminación normal y forzada, con causa registrada | `ExitReason` (normal, usuario, error e interbloqueo); `Simulator::finish` libera los recursos |
| CLI: crear, listar procesos, recursos y colas, forzar terminación, suspender y reanudar | `ui/cli.rs`: menú interactivo |
| Registro de eventos (cambios de estado y asignación de recursos) | `ui/logger.rs` y opción 5 del menú |

## Pruebas

`cargo test` ejecuta las pruebas unitarias (módulos `core`, `ipc` y `ui`) y las de integración de `tests/` (planificación, recursos e IPC).

## Benchmark

`cargo bench` mide el costo de ejecutar cada algoritmo con 200 procesos (sin dependencias externas, con `std::time::Instant`).

## Documentación

El entregable técnico en PDF y el diagrama de estados (`diagrama_estados.png`) están en la carpeta [`docs/`](docs/). Las capturas del simulador están en [`capturas/`](capturas/).

## Licencia

Distribuido bajo licencia MIT. Consulta el archivo [LICENSE](LICENSE).
