import {readFileSync} from 'node:fs'
import {defineConfig} from 'vite'
import vue from '@vitejs/plugin-vue'

const packageJson = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as {version:string}

export default defineConfig({
 plugins:[vue()],
 base:'./',
 define:{__APP_VERSION__:JSON.stringify(packageJson.version)},
 build:{target:'es2022'},
})
