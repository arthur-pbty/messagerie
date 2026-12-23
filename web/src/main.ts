import { mount } from 'svelte';
import App from './App.svelte';
import './styles/base.css';

const target = document.querySelector('#app')!;
// « Ouverture… », que l'app écrit maintenant elle-même.
target.replaceChildren();
mount(App, { target });
