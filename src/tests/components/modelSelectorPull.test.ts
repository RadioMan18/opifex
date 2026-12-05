import { afterEach, describe, it, expect, vi } from 'vitest';
import { mount, type VueWrapper } from '@vue/test-utils';
import ModelSelector from '@/components/ModelSelector.vue';

// The dialog focuses its input, which only works for elements attached to the
// document; unmount after each case so the document listener goes with it.
const mounted: VueWrapper[] = [];

afterEach(() => {
  for (const wrapper of mounted.splice(0)) wrapper.unmount();
});

function mountSelector(overrides: { defaultModel?: string } = {}) {
  const onChange = vi.fn();
  const onPull = vi.fn();
  const wrapper = mount(ModelSelector, {
    attachTo: document.body,
    props: {
      models: [
        {
          name: 'llama3.2',
          size: 2 * 1024 * 1024 * 1024,
          digest: 'abc',
          modifiedAt: '2024-01-01T00:00:00Z',
        },
      ],
      defaultModel: overrides.defaultModel ?? 'llama3.2',
      onChange,
      onPull,
      loading: false,
    },
  });
  mounted.push(wrapper);
  return { wrapper, onChange, onPull };
}

async function openDialog(wrapper: ReturnType<typeof mountSelector>['wrapper']) {
  await wrapper.find('.btn-pull').trigger('click');
}

describe('ModelSelector pull dialog', () => {
  // happy-dom has no window.prompt, as WebView2 does not: the component must not
  // reach for it at all, so a stub records any call.
  it('opens the dialog instead of calling window.prompt', async () => {
    const promptStub = vi.fn();
    (window as unknown as { prompt: typeof promptStub }).prompt = promptStub;
    const { wrapper } = mountSelector();

    expect(wrapper.find('.modal-overlay').exists()).toBe(false);
    await openDialog(wrapper);

    expect(wrapper.find('.modal-overlay').exists()).toBe(true);
    expect(wrapper.find('#pull-model-title').text()).toBe('Pull model');
    expect(promptStub).not.toHaveBeenCalled();
    // Focus lands in the field, so typing and Enter work without clicking it.
    expect(document.activeElement).toBe(wrapper.find('#pull-model-name').element);
    delete (window as unknown as { prompt?: typeof promptStub }).prompt;
  });

  it('cancels without pulling anything', async () => {
    const { wrapper, onPull } = mountSelector();
    await openDialog(wrapper);
    await wrapper.find('.form-input').setValue('mistral');

    await wrapper.find('.btn-cancel').trigger('click');

    expect(onPull).not.toHaveBeenCalled();
    expect(wrapper.find('.modal-overlay').exists()).toBe(false);
  });

  it('refuses a blank name and keeps the dialog open', async () => {
    const { wrapper, onPull } = mountSelector();
    await openDialog(wrapper);
    await wrapper.find('.form-input').setValue('   ');

    await wrapper.findAll('.btn-primary')[0].trigger('click');

    expect(onPull).not.toHaveBeenCalled();
    expect(wrapper.find('.pull-error').text()).toBe('Model name must not be empty');
    expect(wrapper.find('.modal-overlay').exists()).toBe(true);
  });

  it('pulls the trimmed name and closes', async () => {
    const { wrapper, onPull } = mountSelector();
    await openDialog(wrapper);
    await wrapper.find('.form-input').setValue('  codellama  ');

    await wrapper.findAll('.btn-primary')[0].trigger('click');

    expect(onPull).toHaveBeenCalledTimes(1);
    expect(onPull).toHaveBeenCalledWith('codellama');
    expect(wrapper.find('.modal-overlay').exists()).toBe(false);
  });

  it('submits on Enter', async () => {
    const { wrapper, onPull } = mountSelector();
    await openDialog(wrapper);
    await wrapper.find('.form-input').setValue('mistral');
    await wrapper.find('.form-input').trigger('keyup.enter');

    expect(onPull).toHaveBeenCalledWith('mistral');
  });

  it('closes on Escape without pulling', async () => {
    const { wrapper, onPull } = mountSelector();
    await openDialog(wrapper);
    await wrapper.find('.form-input').setValue('mistral');

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await wrapper.vm.$nextTick();

    expect(onPull).not.toHaveBeenCalled();
    expect(wrapper.find('.modal-overlay').exists()).toBe(false);
  });

  it('stops listening for Escape once the dialog is closed', async () => {
    const { wrapper } = mountSelector();
    await openDialog(wrapper);
    await wrapper.find('.btn-cancel').trigger('click');

    // A stray Escape after closing must not reopen or throw.
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.modal-overlay').exists()).toBe(false);
  });

  it('routes the Pull entry in the dropdown to the dialog, not to onChange', async () => {
    const { wrapper, onChange, onPull } = mountSelector();

    await wrapper.find('.model-select').setValue('__pull__');

    expect(onChange).not.toHaveBeenCalled();
    expect(onPull).not.toHaveBeenCalled();
    expect(wrapper.find('.modal-overlay').exists()).toBe(true);
  });
});
