pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Io

Item {
  id: root
  visible: false
  readonly property bool busy: fetch.running
  property bool failed: false
  property var groups: null
  property string pending: ""
  property var last: ({})
  readonly property string helper: decodeURIComponent(String(Qt.resolvedUrl("../preview.py")).replace(/^file:\/\//, ""))

  function prepare(group = "") {
    if (fetch.running) return
    failed = false
    if (groups) {
      if (group) play(group)
      return
    }
    pending = group
    fetch.running = true
  }

  function play(group) {
    if (!groups || !groups[group]) return
    const voice = voices.find(v => !v.running)
    if (!voice) return
    const files = groups[group]
    let index = Math.floor(Math.random() * files.length)
    if (index === last[group]) index = (index + 1) % files.length
    last[group] = index
    voice.command = ["/usr/bin/timeout", "3", "pw-play", "--volume=0.18", files[index]]
    voice.running = true
  }

  Process {
    id: fetch
    command: ["/usr/bin/python3", "-I", root.helper]
    stdout: StdioCollector { id: output }
    onExited: function(code) {
      if (code !== 0) { root.failed = true; return }
      try {
        const result = JSON.parse(output.text)
        if (!["key", "space", "enter"].every(k => Array.isArray(result[k]) && result[k].length))
          throw Error("Missing samples")
        root.groups = result
        if (root.pending) root.play(root.pending)
      } catch (e) { root.failed = true }
    }
  }

  property list<Process> voices: [ Voice {}, Voice {}, Voice {}, Voice {}, Voice {}, Voice {} ]
  component Voice: Process {
    onExited: function(code) { if (code !== 0) root.failed = true }
  }
}
