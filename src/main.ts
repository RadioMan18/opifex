import { createApp } from 'vue'
import { createPinia } from 'pinia'
import './styles/app.css'
// Design tokens are global. `--space-*`, `--type-*` and `--radius-*` used
// to sit in App.vue's scoped `:root`, which compiles to `:root[data-v-…]`
// and never matched `html`. Loaded after Tailwind so the app's `--radius-*`
// values win over its theme defaults.
import './styles/tokens.css'
import App from './App.vue'
// Base Vue Flow styles are required: without them nodes are not absolutely
// positioned, so they stack in document flow and get clipped by the canvas.
import '@vue-flow/core/dist/style.css'

const app = createApp(App)
app.use(createPinia())
app.mount('#app')
