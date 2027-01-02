//! Build script: generates the logo module and the version details.

mod art;
mod metadata;
mod palette;

fn main() {
    art::generate();
    metadata::emit();
}
