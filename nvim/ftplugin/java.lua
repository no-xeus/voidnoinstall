-- Starts (or attaches to) jdtls for the current Java project.
local ok, jdtls = pcall(require, "jdtls")
if not ok then return end

local mason = vim.fn.stdpath("data") .. "/mason/packages"

-- ─── Java versions: change these ───────────────────────────────────────────
-- JDK your project compiles and runs with (also set in build.gradle / pom.xml)
local project_jdk = vim.env.JAVA_HOME or "/usr/lib/jvm/openjdk21"
-- JDK that runs the jdtls server itself
local server_jdk = "/usr/lib/jvm/openjdk21"
-- jdtls 1.61.0 is the newest release that still runs on JDK 21 (1.62+ needs 25)
local jdtls_dir = vim.fn.expand("~/.local/opt/jdtls-1.61.0")
-- To use the newest jdtls from Mason instead (sudo xbps-install openjdk25):
--   server_jdk = "/usr/lib/jvm/openjdk25"
--   jdtls_dir  = mason .. "/jdtls"
-- Extra JDKs jdtls may use for projects that ask for them
local extra_runtimes = {
  -- { name = "JavaSE-25", path = "/usr/lib/jvm/openjdk25" },
}
-- ───────────────────────────────────────────────────────────────────────────

local launcher = vim.fn.glob(jdtls_dir .. "/plugins/org.eclipse.equinox.launcher_*.jar")
if launcher == "" then
  vim.notify("jdtls not found in " .. jdtls_dir, vim.log.levels.ERROR)
  return
end
if not vim.uv.fs_stat(server_jdk .. "/bin/java") then
  vim.notify("JDK for jdtls not found: " .. server_jdk, vim.log.levels.ERROR)
  return
end

local root = vim.fs.root(0, {
  "gradlew", "mvnw", "settings.gradle", "settings.gradle.kts",
  "build.gradle", "build.gradle.kts", "pom.xml", ".git",
}) or vim.fn.getcwd()

-- One jdtls workspace per project
local workspace = vim.fn.stdpath("cache") .. "/jdtls/" .. root:gsub("/", "_")

-- Debug + test bundles (java-debug-adapter, java-test from Mason)
local bundles = {}
local function add(pattern, exclude)
  for _, jar in ipairs(vim.fn.glob(pattern, true, true)) do
    local name = vim.fs.basename(jar)
    if not (exclude and exclude[name]) then table.insert(bundles, jar) end
  end
end
add(mason .. "/java-debug-adapter/extension/server/com.microsoft.java.debug.plugin-*.jar")
add(mason .. "/java-test/extension/server/*.jar", {
  ["com.microsoft.java.test.runner-jar-with-dependencies.jar"] = true,
  ["jacocoagent.jar"] = true,
})

local runtimes = { { name = "JavaSE-21", path = project_jdk, default = true } }
vim.list_extend(runtimes, extra_runtimes)

local cmd = {
  server_jdk .. "/bin/java",
  "-Declipse.application=org.eclipse.jdt.ls.core.id1",
  "-Dosgi.bundles.defaultStartLevel=4",
  "-Declipse.product=org.eclipse.jdt.ls.core.product",
  "-Xmx2g",
  "--add-modules=ALL-SYSTEM",
  "--add-opens", "java.base/java.util=ALL-UNNAMED",
  "--add-opens", "java.base/java.lang=ALL-UNNAMED",
}
local lombok = jdtls_dir .. "/lombok.jar"
if vim.uv.fs_stat(lombok) then table.insert(cmd, "-javaagent:" .. lombok) end
vim.list_extend(cmd, {
  "-jar", launcher,
  "-configuration", jdtls_dir .. "/config_linux",
  "-data", workspace,
})

jdtls.start_or_attach({
  cmd = cmd,
  root_dir = root,
  capabilities = require("blink.cmp").get_lsp_capabilities(),
  settings = {
    java = {
      configuration = {
        runtimes = runtimes,
      },
      signatureHelp = { enabled = true },
      contentProvider = { preferred = "fernflower" }, -- decompile .class files
      inlayHints = { parameterNames = { enabled = "all" } },
      format = { enabled = true },
      completion = {
        favoriteStaticMembers = {
          "org.junit.jupiter.api.Assertions.*",
          "org.mockito.Mockito.*",
        },
      },
    },
  },
  init_options = { bundles = bundles },
  on_attach = function(_, bufnr)
    if #bundles > 0 then jdtls.setup_dap({ hotcodereplace = "auto" }) end

    local map = function(mode, lhs, rhs, desc)
      vim.keymap.set(mode, lhs, rhs, { buffer = bufnr, desc = desc })
    end
    map("n", "<leader>jo", jdtls.organize_imports, "Organize imports")
    map("n", "<leader>jv", jdtls.extract_variable, "Extract variable")
    map("v", "<leader>jv", function() jdtls.extract_variable(true) end, "Extract variable")
    map("n", "<leader>jc", jdtls.extract_constant, "Extract constant")
    map("v", "<leader>jm", function() jdtls.extract_method(true) end, "Extract method")
    map("n", "<leader>jt", jdtls.test_nearest_method, "Test nearest method")
    map("n", "<leader>jT", jdtls.test_class, "Test class")
  end,
})
