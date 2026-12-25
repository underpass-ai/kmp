"""Local Qwen3 embedding encoder; no remote code or network model loading."""
import numpy as np
import torch
from transformers import AutoModel, AutoTokenizer

BATCH_TOKENS = 4096


def resolve_device(device):
    """`auto` takes the GPU when there is one and the processor otherwise."""
    if device == 'auto':
        return 'cuda' if torch.cuda.is_available() else 'cpu'
    return device


def batches(lengths, limit=BATCH_TOKENS):
    """Indices grouped by similar length, so padding never exceeds `limit` tokens."""
    group = []
    for index in sorted(range(len(lengths)), key=lengths.__getitem__):
        if group and (len(group) + 1) * lengths[index] > limit:
            yield group
            group = []
        group.append(index)
    if group:
        yield group


class Encoder:
    instruction = 'Given a question about past conversations, retrieve passages that provide evidence to answer it.'

    def __init__(self, model_path, device='auto', max_tokens=None):
        torch.manual_seed(0)
        self.device, self.max_tokens = resolve_device(device), max_tokens
        self.tokenizer = AutoTokenizer.from_pretrained(model_path, padding_side='left', local_files_only=True)
        self.model = AutoModel.from_pretrained(model_path, dtype=torch.bfloat16,
            attn_implementation='sdpa', local_files_only=True).to(self.device).eval()

    def encode(self, texts):
        limit = self.max_tokens or 32768
        rows = self.tokenizer(texts, truncation=self.max_tokens is not None, max_length=self.max_tokens)['input_ids']
        if max(map(len, rows)) > limit:
            raise ValueError('source exceeds encoder context; truncation forbidden')
        vectors = np.zeros((len(texts), self.model.config.hidden_size), dtype=np.float32)
        for group in batches([len(row) for row in rows]):
            batch = self.tokenizer.pad({'input_ids': [rows[index] for index in group]}, return_tensors='pt')
            with torch.inference_mode():
                states = self.model(**{k: v.to(self.device) for k, v in batch.items()}).last_hidden_state[:, -1]
                vectors[group] = torch.nn.functional.normalize(states.float(), p=2, dim=1).cpu().numpy()
        return vectors

    def query(self, question):
        return self.encode([f'Instruct: {self.instruction}\nQuery: {question}'])[0]
