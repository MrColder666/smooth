# winvd (vendored copy)

A small vendored copy of the Rust bindings from
[Ciantic / lndr27 VirtualDesktopAccessor](https://github.com/lndr27/VirtualDesktopAccessor)
(`winvd` 0.0.45, MIT licence, see [LICENSE.txt](LICENSE.txt)).

Only the library sources are kept. Smooth uses it to switch and create Windows 11
virtual desktops while its own tray host owns the `Shell_TrayWnd` class name.

Local change: `IVirtualDesktopManagerInternal` uses the interface id from
MScholtes/VirtualDesktop v1.21 (`53F5CA0B-158F-4124-900C-057158060B27`), which is
the one Windows 11 23H2 build 22631 expects after its 2024/2025 updates. The
upstream 0.0.45 crate still carries the older `A3175F2D-…` id.
