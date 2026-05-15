//! `mousemove` — emit relative or absolute mouse motion / wheel events.

use clap::Args;

use crate::backend::Backend;
use crate::event::*;
use crate::{Error, Result};

#[derive(Args, Debug)]
pub struct MousemoveArgs {
    /// Move the wheel instead of the pointer (always relative).
    #[arg(short = 'w', long = "wheel", default_value_t = false)]
    pub wheel: bool,

    /// Treat `--xpos` / `--ypos` as absolute screen coordinates.
    /// Not valid with `--wheel`.
    #[arg(short = 'a', long = "absolute", default_value_t = false)]
    pub absolute: bool,

    #[arg(short = 'x', long = "xpos", allow_hyphen_values = true)]
    pub xpos: Option<i32>,

    #[arg(short = 'y', long = "ypos", allow_hyphen_values = true)]
    pub ypos: Option<i32>,

    /// Positional fallback: `mousemove <x> <y>`.
    #[arg(allow_hyphen_values = true)]
    pub coords: Vec<i32>,
}

pub fn run(b: &mut dyn Backend, args: MousemoveArgs) -> Result<()> {
    if args.absolute && args.wheel {
        return Err(Error::InvalidArgument(
            "--absolute is not valid with --wheel".into(),
        ));
    }

    let (x, y) = resolve_coords(&args)?;

    if args.absolute {
        // Teleport to origin (kernel clamps INT32_MIN to 0) then apply
        // the delta. Avoids overflow when the user passes very large
        // absolute coordinates.
        b.emit_rel(REL_X, i32::MIN)?;
        b.emit_rel(REL_Y, i32::MIN)?;
        b.sync()?;
    }

    if args.wheel {
        b.emit_rel(REL_HWHEEL, x)?;
        b.emit_rel(REL_WHEEL, y)?;
        b.sync()?;
    } else {
        b.emit_rel(REL_X, x)?;
        b.emit_rel(REL_Y, y)?;
        b.sync()?;
    }

    Ok(())
}

fn resolve_coords(args: &MousemoveArgs) -> Result<(i32, i32)> {
    match (args.xpos, args.ypos, args.coords.as_slice()) {
        (Some(x), Some(y), []) => Ok((x, y)),
        (None, None, [x, y]) => Ok((*x, *y)),
        _ => Err(Error::InvalidArgument(
            "mousemove requires exactly two coordinates (-x/-y or positional)".into(),
        )),
    }
}
