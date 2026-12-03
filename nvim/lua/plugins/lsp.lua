-- Servers started through Neovim's built-in vim.lsp.enable().
-- Java (nvim-jdtls) and Rust (rustaceanvim) are started by their own plugins.
return {
  "neovim/nvim-lspconfig",
  lazy = false,
  dependencies = { "saghen/blink.cmp", "mason-org/mason.nvim" },
  config = function()
    vim.lsp.config("*", {
      capabilities = require("blink.cmp").get_lsp_capabilities(),
    })

    vim.lsp.config("clangd", {
      cmd = {
        "clangd",
        "--background-index",
        "--clang-tidy",
        "--header-insertion=iwyu",
        "--completion-style=detailed",
      },
    })

    vim.lsp.config("ols", {
      init_options = {
        enable_format = true,
        enable_hover = true,
        enable_snippets = true,
        enable_semantic_tokens = true,
        enable_document_symbols = true,
        enable_inlay_hints = true,
      },
    })

    vim.lsp.config("tinymist", {
      settings = {
        formatterMode = "typstyle",
        exportPdf = "never", -- set to "onSave" to write a PDF on every save
      },
    })

    vim.lsp.config("lua_ls", {
      settings = {
        Lua = {
          workspace = { checkThirdParty = false, library = { vim.env.VIMRUNTIME } },
          diagnostics = { globals = { "vim", "Snacks" } },
        },
      },
    })

    vim.lsp.enable({ "clangd", "ols", "marksman", "tinymist", "lua_ls" })
  end,
}
