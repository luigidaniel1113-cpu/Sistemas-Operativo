//! Simulador de Gestor de Procesos para la materia de Sistemas Operativos.
//!
//! Arquitectura de tres capas:
//! - `core`: PCB, estados, planificador y recursos (CPU y memoria).
//! - `ipc`: canales de mensajes (mpsc) y semáforos (Mutex + Condvar).
//! - `ui`: interfaz de línea de comandos y registro de eventos.
//!
//! El módulo `simulator` orquesta las tres capas.

pub mod core;
pub mod ipc;
pub mod simulator;
pub mod ui;
