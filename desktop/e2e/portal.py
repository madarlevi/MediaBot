"""Stands in for the file dialog of a Linux desktop: portal.py <folder to choose>. Needs python3-dbus and python3-gi."""
import sys
from pathlib import Path

import dbus
import dbus.lowlevel
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib


class Portal(dbus.service.Object):
    @dbus.service.method("org.freedesktop.portal.FileChooser", "ssa{sv}", "o", sender_keyword="sender")
    def OpenFile(self, parent, title, options, sender=None):
        print("asked", "folder" if options.get("directory") else "file", title, flush=True)
        name = sender[1:].replace(".", "_")
        handle = f"/org/freedesktop/portal/desktop/request/{name}/{options['handle_token']}"
        GLib.timeout_add(200, self.answer, sender, handle)
        return dbus.ObjectPath(handle)

    def answer(self, sender, handle):
        signal = dbus.lowlevel.SignalMessage(handle, "org.freedesktop.portal.Request", "Response")
        signal.set_destination(sender)
        uris = dbus.Array([Path(sys.argv[1]).as_uri()], signature="s")
        signal.append(dbus.UInt32(0), dbus.Dictionary({"uris": uris}, signature="sv"), signature="ua{sv}")
        self.connection.send_message(signal)
        return False


DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
name = dbus.service.BusName("org.freedesktop.portal.Desktop", bus)
Portal(bus, "/org/freedesktop/portal/desktop")
print("ready", flush=True)
GLib.MainLoop().run()
