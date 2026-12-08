import { Button, Input } from '@fluxui-dev/react';
import { Form, Head } from '@inertiajs/react';

import AuthLayout from '@/layouts/AuthLayout';
import { usePath } from '@/components/usePath';

interface Props {
    token: string;
    email: string;
}

export default function ResetPassword({ token, email }: Props) {
    const path = usePath();
    return (
        <AuthLayout title="Reset password" description="Please enter your new password below">
            <Head title="Reset password" />

            <Form
                action={path('/reset-password')}
                method="post"
                transform={(data) => ({ ...data, token, email })}
                resetOnError={['password', 'password_confirmation']}
                className="flex flex-col gap-6"
            >
                <Input
                    name="email"
                    type="email"
                    label="Email address"
                    defaultValue={email}
                    autoComplete="username"
                    readOnly
                    variant="filled"
                />

                <Input
                    name="password"
                    type="password"
                    label="Password"
                    placeholder="Password"
                    autoComplete="new-password"
                    autoFocus
                    viewable
                    required
                />

                <Input
                    name="password_confirmation"
                    type="password"
                    label="Confirm password"
                    placeholder="Confirm password"
                    autoComplete="new-password"
                    viewable
                    required
                />

                <Button type="submit" variant="primary" className="w-full">
                    Reset password
                </Button>
            </Form>
        </AuthLayout>
    );
}
