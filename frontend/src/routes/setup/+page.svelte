<script lang="ts">
	import { goto } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import * as Card from '#lib/components/ui/card';
	import * as Field from '#lib/components/ui/field';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { errorMessage } from '#lib/api/errors';
	import { verifyToken } from '#lib/api/ledger';
	import { setToken } from '#lib/auth';

	let token = $state('');
	let pending = $state(false);
	let error = $state<string | null>(null);

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		pending = true;
		error = null;
		try {
			await verifyToken(token);
			setToken(token);
			toast.success('接続しました');
			await goto('/');
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}
</script>

<Card.Root class="w-full max-w-md">
	<Card.Header>
		<div class="mb-2 flex items-center gap-3">
			<img src="/icon.svg" alt="" class="size-9 shrink-0" />
			<span class="font-serif text-[17px] font-semibold tracking-wide">choai</span>
		</div>
		<Card.Title class="font-serif text-lg font-semibold">接続設定</Card.Title>
		<Card.Description>
			アクセストークンを入力して choai に接続します。トークンはこのブラウザに保存されます
		</Card.Description>
	</Card.Header>
	<Card.Content>
		<form onsubmit={submit} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<Field.Field data-invalid={error !== null}>
					<Field.FieldLabel for="token">アクセストークン</Field.FieldLabel>
					<Input
						id="token"
						type="password"
						autocomplete="off"
						bind:value={token}
						aria-invalid={error !== null}
						placeholder="choai serve --token-file の内容"
					/>
					<Field.FieldDescription>
						choai serve --token-file &lt;path&gt; に保存されたトークンを貼り付けます。
					</Field.FieldDescription>
					{#if error !== null}
						<Field.FieldError>{error}</Field.FieldError>
					{/if}
				</Field.Field>
			</Field.FieldGroup>
			{#if error !== null}
				<Alert variant="destructive">
					<AlertDescription>接続できませんでした。トークンを確認してください。</AlertDescription>
				</Alert>
			{/if}
			<Button type="submit" disabled={pending}>
				{#if pending}
					<Spinner data-icon="inline-start" />
					接続を確認中
				{:else}
					接続
				{/if}
			</Button>
		</form>
	</Card.Content>
</Card.Root>
