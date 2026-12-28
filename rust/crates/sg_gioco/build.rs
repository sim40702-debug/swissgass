//! Icona e nome del programma per Windows.
fn main() {
    println!("cargo:rerun-if-changed=../../strumenti/consegna/icona.ico");
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../strumenti/consegna/icona.ico");
        r.set("ProductName", "Swissgass");
        r.set("FileDescription", "Swissgass");
        if let Err(e) = r.compile() {
            println!("cargo:warning=icona non messa: {e}");
        }
    }
}
