"""Minimal StatusNotifier host for the isolated package smoke test."""
import sys
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
name = dbus.service.BusName("org.kde.StatusNotifierWatcher", bus=bus)

class Watcher(dbus.service.Object):
    @dbus.service.method("org.kde.StatusNotifierWatcher", in_signature="s")
    def RegisterStatusNotifierItem(self, service):
        with open(sys.argv[1], "w", encoding="utf-8") as handle:
            handle.write(str(service))

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, interface, key):
        if key == "IsStatusNotifierHostRegistered":
            return dbus.Boolean(True, variant_level=1)
        if key == "ProtocolVersion":
            return dbus.Int32(0, variant_level=1)
        return dbus.Array([], signature="s", variant_level=1)

watcher = Watcher(name, "/StatusNotifierWatcher")
GLib.MainLoop().run()
