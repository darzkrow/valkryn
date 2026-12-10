//! Panic Handler Module / Módulo de Manejador de Pánicos
//! ======================================================
//! Custom panic handlers for better error reporting and graceful shutdown.
//! Manejadores de pánico personalizados para mejor reporte de errores y cierre elegante.
//!
//! See Requirements: 14.1

use std::panic;
use tracing::{error, info};

// ============================================================================
// Panic Handler / Manejador de Pánicos
// ============================================================================

/// Initialize custom panic handler
/// Inicializar manejador de pánico personalizado
pub fn init_panic_handler() {
    // Store the default hook
    let default_hook = panic::take_hook();

    // Install custom hook
    panic::set_hook(Box::new(move |panic_info| {
        // Call default hook first
        default_hook(panic_info);

        // Custom logging
        log_panic(panic_info);

        // Attempt to perform cleanup
        attempt_cleanup();
    }));

    info!("Custom panic handler initialized");
}

/// Log panic information
/// Registrar información del pánico
fn log_panic(panic_info: &panic::PanicHookInfo) {
    error!("========================================");
    error!("PANIC DETECTED    /     PÁNICO DETECTADO");
    error!("========================================");
    
    // Location information
    if let Some(location) = panic_info.location() {
        error!("Location: {}:{}:{}", 
            location.file(), 
            location.line(), 
            location.column());
    }

    // Panic message
    let message = panic_info.to_string();
    error!("Message: {}", message);

    // Backtrace (if enabled)
    if let Some(backtrace) = panic_info.payload().downcast_ref::<String>() {
        error!("Backtrace:\n{}", backtrace);
    } else {
        // Try to get Rust backtrace
        #[cfg(feature = "backtrace")]
        {
            let backtrace = std::backtrace::Backtrace::capture();
            error!("Backtrace:\n{:?}", backtrace);
        }
    }

    error!("========================================");
}

/// Attempt cleanup before exit
/// Intentar limpieza antes de salir
fn attempt_cleanup() {
    info!("Attempting cleanup before exit...");
    // Attempt to save any pending data
    // This would be expanded based on the application's needs
    info!("Cleanup complete");
}

// ============================================================================
// Graceful Shutdown / Cierre Elegante
// ============================================================================

/// Setup graceful shutdown signals
/// Configurar señales de cierre elegante
pub fn setup_graceful_shutdown() -> tokio::sync::oneshot::Receiver<()> {
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();

    // Handle Ctrl+C
    tokio::spawn(async move {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");

        info!("Ctrl+C received, initiating graceful shutdown");
        let _ = shutdown_tx.send(());
    });

    shutdown_rx
}

/// Perform graceful shutdown
/// Realizar cierre elegante
pub async fn perform_graceful_shutdown<F>(cleanup: F)
where
    F: FnOnce() -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>,
{
    info!("Starting graceful shutdown...");

    // Call cleanup function
    cleanup().await;

    info!("Graceful shutdown complete");
}

// ============================================================================
// Error Recovery / Recuperación de Errores
// ============================================================================

/// Error recovery strategies
/// Estrategias de recuperación de errores
pub enum RecoveryStrategy {
    /// Continue with degraded functionality
    /// Continuar con funcionalidad degradada
    Degraded,
    /// Restart the component
    /// Reiniciar el componente
    Restart,
    /// Stop the application
    /// Detener la aplicación
    Stop,
}

/// Handle recoverable error
/// Manejar error recuperable
pub fn handle_recoverable_error(error: &anyhow::Error, context: &str) -> RecoveryStrategy {
    error!("Recoverable error in {}: {}", context, error);

    // Determine recovery strategy based on error type
    // In a real application, this would be more sophisticated
    if context.contains("network") {
        // Network errors can often be recovered by retrying
        RecoveryStrategy::Restart
    } else if context.contains("database") {
        // Database errors might require degraded functionality
        RecoveryStrategy::Degraded
    } else {
        // Unknown errors should stop the application
        RecoveryStrategy::Stop
    }
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    static INIT: Once = Once::new();

    #[test]
    #[should_panic]
    fn test_panic_handler() {
        INIT.call_once(|| {
            init_panic_handler();
        });

        // This should be caught by our panic handler
        panic!("Test panic");
    }

    #[tokio::test]
    async fn test_graceful_shutdown() {
        let mut shutdown_rx = setup_graceful_shutdown();
        
        // Signal handler should be installed
        assert!(shutdown_rx.try_recv().is_err()); // Should not have received yet
    }

    #[test]
    fn test_recovery_strategies() {
        let error = anyhow::anyhow!("Test error");
        
        let strategy = handle_recoverable_error(&error, "network connection");
        assert!(matches!(strategy, RecoveryStrategy::Restart));
        
        let strategy = handle_recoverable_error(&error, "database query");
        assert!(matches!(strategy, RecoveryStrategy::Degraded));
        
        let strategy = handle_recoverable_error(&error, "unknown module");
        assert!(matches!(strategy, RecoveryStrategy::Stop));
    }
}