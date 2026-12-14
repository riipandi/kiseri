//! Rebuilds the crate when the `migrations/` folder changes. The macro cannot track a folder itself, so
//! without this line a migration file added to the folder is not noticed until the crate rebuilds for
//! another reason.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
