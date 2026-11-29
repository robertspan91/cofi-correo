fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/cofi-correo.ico");
        res.set("ProductName", "COFI Correo");
        res.set("FileDescription", "COFI Correo");
        res.set("CompanyName", "COFI Telecomunicaciones SL");
        let _ = res.compile();
    }
}
