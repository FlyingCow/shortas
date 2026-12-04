# landing

The public marketing site (React). It links to the docs at shortas.work.

## Run

```bash
npm install
npm start          # port 3000 by default; react-scripts offers another if it is taken
npm run build
```

In the full compose stack it is served by nginx on port 3002.

## Configuration

The container writes these into `env.js` at startup; `npm start` reads them from the build-time environment instead.

| Variable | Default | Used for |
| --- | --- | --- |
| `REACT_APP_DASHBOARD_URL` | `http://localhost:3000` | "Get started" and the Free and Pro pricing buttons |
| `REACT_APP_SALES_EMAIL` | `sales@shortas.work` | "Contact sales" on the Dedicated pricing option |
