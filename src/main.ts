import { createApp } from 'vue';
import VueFluent from '@creatorsn/vfluent3';
import App from './App.vue';
import './styles/main.css';

const app = createApp(App);
app.use(VueFluent);
app.mount('#app');
