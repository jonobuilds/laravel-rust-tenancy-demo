import '../css/app.css';
import { FluxProvider } from '@fluxui-dev/react/inertia';
import { createInertiaApp, http, router } from '@inertiajs/react';
import { xsrfCookieName } from '@/components/xsrf';

// Send the right workspace's XSRF token in path mode (see components/xsrf.ts).
if (typeof document !== 'undefined') {
    http.setClient({ xsrfCookieName: xsrfCookieName() });
    router.on('navigate', () => http.setClient({ xsrfCookieName: xsrfCookieName() }));
}

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#22B3AE',
    },
    withApp: (app) => <FluxProvider>{app}</FluxProvider>,
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
