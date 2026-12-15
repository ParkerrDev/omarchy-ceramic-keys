pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// One state and one writer for every bar, including mirrored displays.
// Only the user's service listens to keyboards. No per-key events reach QML.
Singleton {
  id: root

  readonly property string home: Quickshell.env("HOME")
  readonly property string config: Quickshell.env("XDG_CONFIG_HOME") || (home + "/.config")
  readonly property var cli: ["/usr/bin/timeout", "-k", "1", "5", home + "/.local/bin/ceramickeys"]
  property string mode: "loading"
  property bool canPreview: false
  property bool playing: false
  property int volume: 0
  property string output: ""
  property var devices: []
  property bool listed: false
  property bool failed: false
  readonly property bool busy: writer.running
  readonly property bool reading: reader.running
  property bool pending: false
  property bool listPending: false
  property int draft: -1
  readonly property int level: draft >= 0 ? draft : volume

  function refresh(withDevices = false) {
    listPending = listPending || withDevices
    if (writer.running || reader.running) {
      pending = true
      return
    }
    pending = false
    reader.listing = listPending
    listPending = false
    reader.command = cli.concat(reader.listing ? ["panel", "outputs"] : ["panel"])
    reader.running = true
  }

  function read(text, listing) {
    let data
    try { data = JSON.parse(text) } catch (e) { return false }
    if (!data || typeof data.installed !== "boolean" || typeof data.running !== "boolean"
        || !Number.isInteger(data.volume) || data.volume < 0 || data.volume > 100
        || typeof data.output !== "string" || data.output.length > 256) return false
    if (listing) {
      listed = Array.isArray(data.devices) && data.devices.length <= 64
      const next = listed ? data.devices.filter(name => typeof name === "string" && name.length > 0 && name.length <= 256) : []
      if (JSON.stringify(next) !== JSON.stringify(devices)) devices = next
    }
    canPreview = data.preview === true
    playing = data.running
    volume = data.volume
    output = data.output
    mode = data.installed ? "ready" : "setup"
    return true
  }

  function write(args) {
    if (mode !== "ready" || busy) return
    failed = false
    writer.action = args[0]
    writer.command = cli.concat(args)
    writer.running = true
  }

  function setVolume(value) {
    draft = Math.min(100, Math.max(0, Math.round(value)))
    commit.restart()
  }

  Timer {
    id: commit
    interval: 140
    onTriggered: {
      if (root.draft < 0) return
      if (root.busy) return
      if (root.mode === "ready") root.write(["volume", String(root.draft)])
      else root.draft = -1
    }
  }

  Process {
    id: reader
    property bool listing: false
    stdout: StdioCollector { id: snapshot }
    stderr: StdioCollector { id: diagnostic }
    onExited: function(code) {
      if (!writer.running && !root.pending) {
        if (code === 127 || diagnostic.text.startsWith("ceramickeys: usage:")) root.mode = "setup"
        else if (code !== 0 || !root.read(snapshot.text, listing)) root.mode = "error"
      }
      if (root.pending) {
        root.listPending = root.listPending || listing
        Qt.callLater(root.refresh)
      }
    }
  }

  Process {
    id: writer
    property string action: ""
    stdout: StdioCollector {}
    stderr: StdioCollector {}
    onExited: function(code) {
      root.failed = code !== 0
      if (action === "volume") {
        const requested = Number(command[command.length - 1])
        if (!root.failed) root.volume = requested
        if (root.draft === requested) root.draft = -1
      }
      if (root.draft >= 0) commit.restart()
      Qt.callLater(root.refresh, action === "output")
    }
  }

  FileView {
    path: root.config + "/ceramickeys/config.toml"
    printErrors: false
    preload: false
    watchChanges: true
    onFileChanged: root.refresh()
  }

  // systemd removes the runtime file when the service stops. Repainting
  // status while typing must never launch another command.
  FileView {
    path: Quickshell.env("XDG_RUNTIME_DIR") + "/ceramickeys/status"
    printErrors: false
    watchChanges: true
    onFileChanged: reload()
    onLoaded: if (root.mode === "ready" && !root.playing) root.refresh()
    onLoadFailed: if (root.mode === "ready" && root.playing) root.refresh()
  }

  Component.onCompleted: refresh()
}
