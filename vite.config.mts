import {defineConfig} from "vitest/config"
import tailwind from "@tailwindcss/vite"
export default defineConfig({
 test:{include:["tests/**/*.test.ts"]},
 envDir:false,plugins:[tailwind()],
 build:{rolldownOptions:{output:{codeSplitting:{groups:[{name:"react",test:/[\\/]node_modules[\\/](?:react|react-dom|scheduler)[\\/]/},{name:"primitives",test:/[\\/]node_modules[\\/]@radix-ui[\\/]/}]}},onwarn(warn,defaultHandler){if(warn.code!=="MODULE_LEVEL_DIRECTIVE")defaultHandler(warn)}}},
 resolve:{alias:{"@":decodeURIComponent(new URL("./src/shadcn",import.meta.url).pathname).replace(/^\/(\w:)/,"$1")}},
 server:{host:"127.0.0.1",port:1420,strictPort:true,watch:{ignored:["**/src-tauri/**","**/mail/**","**/mcp/**"]}}
})
