fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/instalador.ico");
        res.set("ProductName", "Instalador de COFI");
        res.set("FileDescription", "Instalador de la suite de COFI");
        res.set("CompanyName", "COFI Telecomunicaciones SL");
        let _ = res.compile();
    }
}
