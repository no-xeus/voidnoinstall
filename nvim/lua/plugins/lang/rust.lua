return {
  {
    -- Starts rust-analyzer itself (from rustup); don't enable rust_analyzer in lsp.lua.
    "mrcjkb/rustaceanvim",
    lazy = false, -- the plugin is already lazy internally
    init = function()
      vim.g.rustaceanvim = {
        server = {
          default_settings = {
            ["rust-analyzer"] = {
              check = { command = "clippy" },
              cargo = { allFeatures = true },
            },
          },
        },
      }
    end,
  },
  {
    "saecki/crates.nvim",
    event = "BufRead Cargo.toml",
    opts = { lsp = { enabled = true, actions = true, completion = true, hover = true } },
  },
}
