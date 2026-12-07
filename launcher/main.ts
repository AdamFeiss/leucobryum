import { createApp } from 'vue';
import { initTheme } from '@/theme';
import Launcher from './Launcher.vue';
import './launcher.css';

initTheme();
createApp(Launcher).mount('#app');
