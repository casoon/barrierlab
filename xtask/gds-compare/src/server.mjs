// Standalone static server for manual inspection of the fixtures
// (http://127.0.0.1:$PORT/...). The runners start their own instance.

import { BASE_URL, GDS_DIR, startServer } from './lib.mjs';

await startServer();
console.log(`Serving ${GDS_DIR} on ${BASE_URL} (baseline page: ${BASE_URL}__baseline__.html)`);
