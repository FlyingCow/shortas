// keycloak-js 26 publishes its typings only through package.json "exports",
// which TypeScript 4.9's "node" module resolution (used by react-scripts)
// does not read. Point the bare specifier at the bundled declarations;
// runtime resolution is webpack's and already honors "exports".
// Remove once the dashboard moves to TypeScript 5 with "bundler" resolution.
declare module 'keycloak-js' {
  import Keycloak from 'keycloak-js/lib/keycloak';
  export * from 'keycloak-js/lib/keycloak';
  export default Keycloak;
}
