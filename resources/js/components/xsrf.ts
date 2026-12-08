/**
 * The XSRF cookie for this page. In path mode (`/t/{key}/…`) the server gives each workspace
 * its own cookie, `XSRF-TOKEN_{key}`, beside the central site's `XSRF-TOKEN` on the same host.
 */
export function xsrfCookieName(): string {
    const match = window.location.pathname.match(/^\/t\/([^/]+)/);
    if (match) {
        const scoped = `XSRF-TOKEN_${match[1]}`;
        if (document.cookie.split('; ').some((cookie) => cookie.startsWith(`${scoped}=`))) {
            return scoped;
        }
    }
    return 'XSRF-TOKEN';
}

export function xsrfToken(): string {
    const name = `${xsrfCookieName()}=`;
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith(name));
    return cookie ? decodeURIComponent(cookie.slice(name.length)) : '';
}
