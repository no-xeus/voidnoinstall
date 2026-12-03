return {
  {
    -- Live preview in the browser; uses the system tinymist (no download).
    "chomosuke/typst-preview.nvim",
    ft = "typst",
    version = "1.*",
    opts = { dependencies_bin = { tinymist = "tinymist" } },
    keys = {
      { "<leader>tp", "<cmd>TypstPreviewToggle<cr>", desc = "Typst preview", ft = "typst" },
    },
  },
}
