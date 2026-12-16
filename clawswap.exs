# clawswap (https://github.com/cbishopvelti/clawswap): runs the Beep server (server/) in a zellij
# or tmux session and switches the checkout between branches from its page, a Stream Deck key or
# `clawswap switch <branch>`. Start it from this folder with `clawswap up`; the page is at
# http://localhost:27390/p/beep, and the server's pages show it in a bar at the bottom in dev.
[
  name: "beep",
  base: "main",
  servers: [
    # `mix holo` is `mix phx.server` with Hologram on. It runs the migrations itself when the app
    # starts: the bdb node is embedded, so `mix ecto.migrate` can't. Port 4017 (PORT), the one the
    # phone app's Server card suggests. It's on the local network, so a phone on the same Wi-Fi
    # can sign in and sync (DEV_LOCAL_ONLY=1 keeps it to this machine).
    web: [command: "iex -S mix holo", cwd: "server", port: 4017, match: ~r/mix holo/]
  ],
  # An empty shell in server/, under the clawswap pane.
  panes: [shell: [cwd: "server"]],
  prepare: [
    # bdb is a path dependency of the server and the phone app: a checkout next to this repo
    # (or at BDB_PATH). bin/ensure-bdb clones it when it's missing and fast-forwards a clean main.
    [label: "Checking out bdb", run: "bin/ensure-bdb"],
    [label: "mix setup", run: "test -d deps || mix setup", cwd: "server"]
  ],
  steps: [
    # Every switch: the server and the phone app build against bdb's main, which moves on its own.
    [name: "bdb", label: "Updating bdb", when: ~r/./, run: "bin/ensure-bdb"],
    [name: "deps", label: "mix deps.get", when: ["server/mix.exs", "server/mix.lock"], run: "mix deps.get", cwd: "server"],
    [name: "assets", label: "Installing esbuild and Tailwind", when: "server/config/config.exs", run: "mix assets.setup", cwd: "server"]
    # No Android step: the server's Apps page builds the phone app from a branch when asked, in a
    # worktree of its own (server/tmp/apk-build), and installs it over adb.
  ]
]
