//! L'installateur de l'app Windows : un petit programme, suivi de l'app compressée.
//! Ce qui n'a pas besoin de Windows est ici, et s'essaie partout.
#![deny(unsafe_code)]

mod pack;
mod swap;

pub use pack::{Broken, Pack, wrap};
pub use swap::{recover, replace};
