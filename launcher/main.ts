import { initTheme } from '@/theme';
import { createApp } from 'vue';
import Launcher from './Launcher.vue';
import './launcher.css';

initTheme();
createApp(Launcher).mount('#app');
