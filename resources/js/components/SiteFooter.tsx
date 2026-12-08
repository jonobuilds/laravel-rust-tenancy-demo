import { usePage } from '@inertiajs/react';

export default function SiteFooter() {
    const { repository_url, package_version } = usePage().props;

    return (
        <footer className="border-t border-line px-6 py-8 text-sm text-muted">
            <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4">
                <p>
                    An unofficial demo of{' '}
                    <a
                        className="font-mono text-teal-text underline-offset-2 hover:underline"
                        href="https://crates.io/crates/laravel-rust-tenancy"
                    >
                        laravel-rust-tenancy {package_version}
                    </a>
                    . Not affiliated with Laravel.
                </p>
                <p className="flex gap-4">
                    <a className="hover:text-ink" href="https://jonobuilds.github.io/laravel-rust-tenancy/">
                        Documentation
                    </a>
                    <a className="hover:text-ink" href={repository_url}>
                        Source of this demo
                    </a>
                </p>
            </div>
        </footer>
    );
}
