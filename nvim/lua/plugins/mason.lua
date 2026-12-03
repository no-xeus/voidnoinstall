-- Mason only installs what Void doesn't package.
-- From system/rustup (not Mason): clangd, clang-format, lldb-dap, rust-analyzer,
-- rustfmt, tinymist, lua-language-server.
return {
  { "mason-org/mason.nvim", lazy = false, opts = {} },
  {
    "WhoIsSethDaniel/mason-tool-installer.nvim",
    lazy = false,
    dependencies = { "mason-org/mason.nvim" },
    opts = {
      ensure_installed = {
        -- Java
        "jdtls", "java-debug-adapter", "java-test",
        -- Odin
        "ols",
        -- Rust debugging (rustaceanvim prefers codelldb)
        "codelldb",
        -- Markdown
        "marksman", "markdownlint-cli2", "prettier",
        -- Lua (for editing this config)
        "stylua",
      },
    },
  },
}
