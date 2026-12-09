//! wasmi (pure-Rust interpreter — no JIT, so it is allowed on iOS) runtime.
//!
//! The fence: before instantiation every import of the module is checked
//! against [`DRAW_GRANTS`] (module `env`, known name, exact f64 signature,
//! functions only). The linker is then populated with *only* the grants, so
//! even a bug in the check could not hand the seed anything else.

use wasmi::{Caller, Config, Engine, ExternType, Linker, Module, Store, TypedFunc, ValType};

use crate::domain::color::{from_hsl, from_hue, from_rgb};
use crate::domain::error::SeedError;
use crate::domain::frame::Frame;
use crate::domain::grants::{self, DATA_SLOTS, DRAW_GRANTS, MODULE};
use crate::repository::DrawHost;
use crate::service::seed_runtime::{RuntimeLimits, SeedRuntime};

/// Store data: the backend plus host-owned interaction state.
struct HostState {
    host: Box<dyn DrawHost>,
    pointer: (f64, f64, bool),
    slots: [f64; DATA_SLOTS],
}

/// wasmi implementation of [`SeedRuntime`].
pub struct WasmiSeedRuntime {
    store: Store<HostState>,
    run: TypedFunc<(f64, f64, f64), f64>,
    limits: RuntimeLimits,
    css: (u32, u32),
    last_fuel: u64,
}

/// Refuse any import outside the draw grants.
fn check_imports(module: &Module) -> Result<(), SeedError> {
    for imp in module.imports() {
        let refuse = |reason: &str| SeedError::UngrantedImport {
            module: imp.module().to_owned(),
            name: imp.name().to_owned(),
            reason: reason.to_owned(),
        };
        if imp.module() != MODULE {
            return Err(refuse("only the env namespace is granted"));
        }
        let ExternType::Func(ty) = imp.ty() else {
            return Err(refuse("only function imports are granted"));
        };
        let grant = grants::find(imp.name()).ok_or_else(|| refuse("not a draw primitive"))?;
        let params_ok =
            ty.params().len() == grant.arity && ty.params().iter().all(|p| *p == ValType::F64);
        let results_ok = if grant.returns {
            ty.results() == [ValType::F64]
        } else {
            ty.results().is_empty()
        };
        if !(params_ok && results_ok) {
            return Err(refuse("signature differs from the grant"));
        }
    }
    Ok(())
}

fn slot(i: f64) -> Option<usize> {
    // floor + range check before the cast: negative / NaN / huge never index
    if (0.0..32.0).contains(&i) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(i as usize)
    } else {
        None
    }
}

/// Define exactly the draw grants on the linker.
fn link_grants(linker: &mut Linker<HostState>) -> Result<(), wasmi::Error> {
    type C<'a> = Caller<'a, HostState>;
    linker.func_wrap(MODULE, "sin", |x: f64| x.sin())?;
    linker.func_wrap(MODULE, "cos", |x: f64| x.cos())?;
    linker.func_wrap(MODULE, "hue", |mut c: C, v: f64| c.data_mut().host.set_color(from_hue(v)))?;
    linker.func_wrap(MODULE, "rgb", |mut c: C, r: f64, g: f64, b: f64| {
        c.data_mut().host.set_color(from_rgb(r, g, b));
    })?;
    linker.func_wrap(MODULE, "hsl", |mut c: C, h: f64, s: f64, l: f64| {
        c.data_mut().host.set_color(from_hsl(h, s, l));
    })?;
    linker.func_wrap(MODULE, "disc", |mut c: C, x: f64, y: f64, r: f64| c.data_mut().host.disc(x, y, r))?;
    linker.func_wrap(MODULE, "ring", |mut c: C, x: f64, y: f64, r: f64| c.data_mut().host.ring(x, y, r))?;
    linker.func_wrap(MODULE, "arc", |mut c: C, x: f64, y: f64, r: f64, a0: f64, a1: f64| {
        c.data_mut().host.arc(x, y, r, a0, a1);
    })?;
    linker.func_wrap(MODULE, "line", |mut c: C, x1: f64, y1: f64, x2: f64, y2: f64| {
        c.data_mut().host.line(x1, y1, x2, y2);
    })?;
    linker.func_wrap(MODULE, "glow", |mut c: C, x: f64, y: f64, r: f64| c.data_mut().host.glow(x, y, r))?;
    linker.func_wrap(MODULE, "mx", |c: C| c.data().pointer.0)?;
    linker.func_wrap(MODULE, "my", |c: C| c.data().pointer.1)?;
    linker.func_wrap(MODULE, "down", |c: C| if c.data().pointer.2 { 1.0 } else { 0.0 })?;
    linker.func_wrap(MODULE, "get", |c: C, i: f64| slot(i).map_or(0.0, |s| c.data().slots[s]))?;
    linker.func_wrap(MODULE, "set", |mut c: C, i: f64, v: f64| {
        if let Some(s) = slot(i) {
            c.data_mut().slots[s] = v;
        }
    })?;
    debug_assert_eq!(DRAW_GRANTS.len(), 15, "every grant must be linked above");
    Ok(())
}

impl WasmiSeedRuntime {
    /// Validate, fence-check and instantiate a draw seed.
    ///
    /// # Errors
    /// `InvalidModule`, `UngrantedImport`, `BadEntry`, or `Trap` from a start function.
    pub fn load(wasm: &[u8], host: Box<dyn DrawHost>, limits: RuntimeLimits) -> Result<Self, SeedError> {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm).map_err(|e| SeedError::InvalidModule(e.to_string()))?;
        check_imports(&module)?;
        let mut linker = Linker::new(&engine);
        link_grants(&mut linker).map_err(|e| SeedError::InvalidModule(e.to_string()))?;
        let state = HostState { host, pointer: (-1.0, -1.0, false), slots: [0.0; DATA_SLOTS] };
        let mut store = Store::new(&engine, state);
        store
            .set_fuel(limits.fuel_per_frame)
            .map_err(|e| SeedError::Trap(e.to_string()))?;
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|e| SeedError::Trap(e.to_string()))?;
        let run = instance
            .get_typed_func::<(f64, f64, f64), f64>(&store, "run")
            .map_err(|e| SeedError::BadEntry(e.to_string()))?;
        Ok(Self { store, run, limits, css: (0, 0), last_fuel: 0 })
    }
}

impl SeedRuntime for WasmiSeedRuntime {
    fn resize(&mut self, css_w: u32, css_h: u32, scale: f32) -> Result<(), SeedError> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let dev = |v: u32| (f64::from(v) * f64::from(scale)).round() as u32;
        self.store.data_mut().host.resize(dev(css_w), dev(css_h), scale)?;
        self.css = (css_w, css_h);
        Ok(())
    }

    fn render(&mut self, t: f64, w_jitter: f64) -> Result<(), SeedError> {
        let budget = self.limits.fuel_per_frame;
        self.store.set_fuel(budget).map_err(|e| SeedError::Trap(e.to_string()))?;
        self.store.data_mut().host.begin_frame();
        let w = f64::from(self.css.0) + w_jitter;
        let h = f64::from(self.css.1);
        let out = self.run.call(&mut self.store, (t, w, h));
        let left = self.store.get_fuel().unwrap_or(0);
        self.last_fuel = budget.saturating_sub(left);
        match out {
            Ok(_) => Ok(()),
            Err(e) if e.as_trap_code() == Some(wasmi::TrapCode::OutOfFuel) => {
                Err(SeedError::OutOfFuel { budget })
            }
            Err(e) => Err(SeedError::Trap(e.to_string())),
        }
    }

    fn set_pointer(&mut self, x: f64, y: f64, down: bool) {
        self.store.data_mut().pointer = (x, y, down);
    }

    fn frame(&self) -> Frame {
        self.store.data().host.snapshot()
    }

    fn frame_premultiplied(&self) -> Frame {
        self.store.data().host.snapshot_premultiplied()
    }

    fn last_fuel_used(&self) -> u64 {
        self.last_fuel
    }
}
