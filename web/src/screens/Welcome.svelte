<script lang="ts">
  import { text } from '../lib/messages.ts';
  import AndroidApp from '../parts/AndroidApp.svelte';
  import Title from '../parts/Title.svelte';
</script>

<Title text={text.welcome.title} />
<p>{text.welcome.intro}</p>
<p class="actions">
  <a class="button primary" href="#inscription">{text.welcome.signUp}</a>
  <a class="button" href="#connexion">{text.welcome.login}</a>
</p>
<AndroidApp />
