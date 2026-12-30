//! One registered module: its lock, its state and the containment of its faults.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::ai::Hub;
use crate::{AppError, ErrorCode, Manifest, Module, ModuleState, Touched};

pub(crate) type Listener = OnceLock<Box<dyn Fn(Touched) + Send + Sync>>;

#[derive(Default)]
pub(crate) struct Flags {
    /// A call holds the module's lock.
    busy: bool,
    /// A change is waiting for that call to finish.
    pending: Option<Touched>,
}

/// Delivers "something changed", holding it back while the module that said so is being called.
/// Both flags share one lock, so a change is either delivered at once or seen by the next flush.
pub(crate) struct Signal {
    /// The module it speaks for.
    pub(crate) module: &'static str,
    pub(crate) flags: Mutex<Flags>,
    pub(crate) listener: Arc<Listener>,
}

impl Signal {
    fn flags(&self) -> MutexGuard<'_, Flags> {
        self.flags.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The module's own data changed.
    pub(crate) fn raise(&self) {
        self.say(Touched::Module(self.module));
    }

    fn say(&self, touched: Touched) {
        {
            let mut flags = self.flags();
            if flags.busy {
                if flags.pending != Some(Touched::Everything) {
                    flags.pending = Some(touched);
                }
                return;
            }
        }
        self.notify(touched);
    }

    pub(crate) fn hold(&self) -> Busy<'_> {
        self.flags().busy = true;
        Busy(self)
    }

    pub(crate) fn flush(&self) {
        let pending = self.flags().pending.take();
        if let Some(touched) = pending {
            self.notify(touched);
        }
    }

    fn notify(&self, touched: Touched) {
        if let Some(listener) = self.listener.get() {
            listener(touched);
        }
    }
}

pub(crate) struct Busy<'a>(&'a Signal);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.flags().busy = false;
    }
}

pub(crate) struct Running {
    pub(crate) module: Box<dyn Module>,
    pub(crate) state: ModuleState,
}

pub(crate) struct Slot {
    pub(crate) manifest: Manifest,
    pub(crate) running: Mutex<Running>,
    pub(crate) signal: Arc<Signal>,
    /// Told when the module stops, so that its requests to AI do.
    pub(crate) ai: Arc<Hub>,
}

impl Slot {
    pub(crate) fn lock(&self) -> MutexGuard<'_, Running> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does `work` holding the module's lock, then delivers any change signalled meanwhile.
    pub(crate) fn with<T>(&self, work: impl FnOnce(&mut Running) -> T) -> T {
        let result = {
            let mut running = self.lock();
            // Declared after the lock, so cleared before it is released.
            let _busy = self.signal.hold();
            work(&mut running)
        };
        self.signal.flush();
        result
    }

    /// Runs `call` on the module, turning a panic into an error.
    pub(crate) fn contained<T>(
        &self,
        running: &mut Running,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let result = catch_unwind(AssertUnwindSafe(|| call(running.module.as_mut())));
        result.unwrap_or_else(|panic| {
            Err(AppError {
                details: Some(panic_text(panic.as_ref())),
                ..AppError::new(
                    ErrorCode::ModuleFailed,
                    format!("{} stopped unexpectedly.", self.manifest.name),
                )
            })
        })
    }

    /// Stops the module and records why.
    pub(crate) fn fail(&self, running: &mut Running, reason: String) {
        self.ai.end_session(self.manifest.id);
        // Best effort: the module is already broken.
        let _ = self.contained(running, |m| m.stop());
        running.state = ModuleState::Failed { reason };
        // It is off now, which others may show too.
        self.signal.say(Touched::Everything);
    }

    /// Calls a running module. A fault of the module's own marks it failed.
    pub(crate) fn call<T>(
        &self,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.call_then(call, |result| result)
    }

    /// As `call`, handing the result to `then` before the module's lock is let go.
    pub(crate) fn call_then<T, U>(
        &self,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
        then: impl FnOnce(Result<T, AppError>) -> U,
    ) -> U {
        self.with(|running| then(self.call_locked(running, call)))
    }

    fn call_locked<T>(
        &self,
        running: &mut Running,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        match &running.state {
            ModuleState::On => {}
            ModuleState::Off => {
                return Err(AppError::validation(format!(
                    "{} is turned off.",
                    self.manifest.name
                )));
            }
            ModuleState::Failed { reason } => {
                return Err(AppError::new(ErrorCode::ModuleFailed, reason.clone()));
            }
        }
        match self.contained(running, call) {
            Err(e) if !e.spares_module() => {
                self.fail(running, e.message.clone());
                Err(AppError {
                    code: ErrorCode::ModuleFailed,
                    ..e
                })
            }
            other => other,
        }
    }
}

fn panic_text(panic: &(dyn Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "The module panicked.".into())
}
