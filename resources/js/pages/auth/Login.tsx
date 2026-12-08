import { Button, Callout, Checkbox, Input, Link } from '@fluxui-dev/react';
import { Form, Head, usePage } from '@inertiajs/react';

import AuthLayout from '@/layouts/AuthLayout';
import { usePath } from '@/components/usePath';

export default function Login() {
    const path = usePath();
    const { status } = usePage().props;

    return (
        <AuthLayout
            title="Log in to your account"
            description="Enter your email and password below to log in"
            footer={
                <>
                    Don't have an account? <Link href={path('/register')}>Sign up</Link>
                </>
            }
        >
            <Head title="Log in" />

            {status && <Callout variant="success" heading={status} className="mb-6" />}

            <Form action={path('/login')} method="post" resetOnError={['password']} className="flex flex-col gap-6">
                <Input
                    name="email"
                    type="email"
                    label="Email address"
                    placeholder="email@example.com"
                    autoComplete="email"
                    autoFocus
                    required
                />

                <div className="relative">
                    <Input
                        name="password"
                        type="password"
                        label="Password"
                        placeholder="Password"
                        autoComplete="current-password"
                        viewable
                        required
                    />
                    <Link href={path('/forgot-password')} variant="subtle" className="absolute end-0 top-0 text-sm">
                        Forgot password?
                    </Link>
                </div>

                <Checkbox name="remember" label="Remember me" />

                <Button type="submit" variant="primary" className="w-full">
                    Log in
                </Button>
            </Form>
        </AuthLayout>
    );
}
