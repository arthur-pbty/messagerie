import { startServer } from '../server.ts';

export default () =>
  startServer(process.env.MESSAGERIE_LISTEN!, { MESSAGERIE_TRUST_PROXY: 'oui' });
