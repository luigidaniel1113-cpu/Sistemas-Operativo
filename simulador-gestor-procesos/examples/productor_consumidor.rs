//! Problema clásico Productor–Consumidor con semáforos y buffer acotado.
//! Ejecutar con: cargo run --example productor_consumidor

use simulador_gestor_procesos::ipc::semaphore::Semaphore;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const CAPACIDAD: usize = 3;
const PRODUCTORES: usize = 2;
const CONSUMIDORES: usize = 2;
const ITEMS_POR_PRODUCTOR: usize = 10;

fn main() {
    let total = PRODUCTORES * ITEMS_POR_PRODUCTOR;
    assert_eq!(total % CONSUMIDORES, 0, "los ítems deben repartirse por igual");
    let items_por_consumidor = total / CONSUMIDORES;

    println!("[IPC] Buffer acotado de {} posiciones", CAPACIDAD);
    println!(
        "[IPC] {} productores x {} ítems, {} consumidores\n",
        PRODUCTORES, ITEMS_POR_PRODUCTOR, CONSUMIDORES
    );

    let buffer: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
    let huecos = Semaphore::new(CAPACIDAD as u32); // espacios libres
    let elementos = Semaphore::new(0); // ítems disponibles
    let consumidos: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let mut hilos = Vec::new();

    for id in 1..=PRODUCTORES {
        let buffer = Arc::clone(&buffer);
        let huecos = huecos.clone();
        let elementos = elementos.clone();
        hilos.push(thread::spawn(move || {
            for n in 0..ITEMS_POR_PRODUCTOR {
                let item = format!("item_{}_{}", id, n);
                huecos.wait();
                {
                    let mut buf = buffer.lock().unwrap();
                    buf.push_back(item.clone());
                    println!(
                        "[Productor-{}] produce  {:<9} (buffer: {}/{})",
                        id,
                        item,
                        buf.len(),
                        CAPACIDAD
                    );
                }
                elementos.signal();
                thread::sleep(Duration::from_millis(30));
            }
        }));
    }

    for id in 1..=CONSUMIDORES {
        let buffer = Arc::clone(&buffer);
        let huecos = huecos.clone();
        let elementos = elementos.clone();
        let consumidos = Arc::clone(&consumidos);
        hilos.push(thread::spawn(move || {
            for _ in 0..items_por_consumidor {
                elementos.wait();
                let item = {
                    let mut buf = buffer.lock().unwrap();
                    let item = buf.pop_front().expect("el semáforo garantiza un ítem");
                    println!(
                        "[Consumidor-{}] consume {:<9} (buffer: {}/{})",
                        id,
                        item,
                        buf.len(),
                        CAPACIDAD
                    );
                    item
                };
                huecos.signal();
                consumidos.lock().unwrap().push(item);
                thread::sleep(Duration::from_millis(60));
            }
        }));
    }

    for hilo in hilos {
        hilo.join().unwrap();
    }

    let consumidos_total = consumidos.lock().unwrap().len();
    let mut unicos = consumidos.lock().unwrap().clone();
    unicos.sort();
    unicos.dedup();
    let correcto = consumidos_total == total && unicos.len() == total;

    println!(
        "\n[IPC] {} ítems producidos / {} consumidos / {} únicos",
        total,
        consumidos_total,
        unicos.len()
    );
    if correcto {
        println!("[IPC] ✓ Sin pérdidas, duplicados ni condiciones de carrera");
    } else {
        println!("[IPC] ✗ Se detectó pérdida o duplicado de ítems");
    }
}
