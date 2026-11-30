//! Pool de recursos limitados: 1 núcleo de CPU y 4096 MB de memoria.

pub const TOTAL_CPU_CORES: u8 = 1;
pub const TOTAL_MEMORY_MB: u32 = 4096;

#[derive(Debug, Clone)]
pub struct ResourcePool {
    pub cpu_cores_free: u8,
    pub memory_free_mb: u32,
}

impl ResourcePool {
    pub fn new() -> Self {
        ResourcePool {
            cpu_cores_free: TOTAL_CPU_CORES,
            memory_free_mb: TOTAL_MEMORY_MB,
        }
    }

    /// Solicita recursos. Si no hay suficientes devuelve un error descriptivo
    /// (detección de conflicto) y no modifica el pool.
    pub fn request(&mut self, cpu: u8, mem_mb: u32) -> Result<(), String> {
        if self.cpu_cores_free < cpu {
            return Err(format!(
                "Conflicto: CPU no disponible ({} núcleo(s) libre(s))",
                self.cpu_cores_free
            ));
        }
        if self.memory_free_mb < mem_mb {
            return Err(format!(
                "Conflicto: memoria insuficiente ({} MB libres, se pidieron {} MB)",
                self.memory_free_mb, mem_mb
            ));
        }
        self.cpu_cores_free -= cpu;
        self.memory_free_mb -= mem_mb;
        Ok(())
    }

    /// Libera recursos sin exceder la capacidad total del sistema.
    pub fn release(&mut self, cpu: u8, mem_mb: u32) {
        self.cpu_cores_free = self.cpu_cores_free.saturating_add(cpu).min(TOTAL_CPU_CORES);
        self.memory_free_mb = self.memory_free_mb.saturating_add(mem_mb).min(TOTAL_MEMORY_MB);
    }

    pub fn memory_used_mb(&self) -> u32 {
        TOTAL_MEMORY_MB - self.memory_free_mb
    }
}

impl Default for ResourcePool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solicitud_y_liberacion() {
        let mut pool = ResourcePool::new();
        assert!(pool.request(1, 1000).is_ok());
        assert_eq!(pool.cpu_cores_free, 0);
        assert_eq!(pool.memory_free_mb, 3096);
        pool.release(1, 1000);
        assert_eq!(pool.cpu_cores_free, 1);
        assert_eq!(pool.memory_free_mb, 4096);
    }

    #[test]
    fn detecta_conflictos_sin_modificar_el_pool() {
        let mut pool = ResourcePool::new();
        assert!(pool.request(2, 0).is_err());
        assert!(pool.request(0, 5000).is_err());
        assert_eq!(pool.cpu_cores_free, 1);
        assert_eq!(pool.memory_free_mb, 4096);
    }

    #[test]
    fn liberar_de_mas_no_excede_el_total() {
        let mut pool = ResourcePool::new();
        pool.release(3, 9999);
        assert_eq!(pool.cpu_cores_free, TOTAL_CPU_CORES);
        assert_eq!(pool.memory_free_mb, TOTAL_MEMORY_MB);
    }
}
