// Package ghwrite is the Git Data API write client for run
// results filing (TODO T-H.14): one commit per finished run
// into the owner's results repo, built from blobs and a tree
// so the commit carries exactly the run's files plus the
// index update, nothing else. The client is transport only:
// it holds one installation token and talks to one API base.
// Which repo it may touch is the caller's assertion, made
// before the client is built; the client never chooses a
// target on its own, and it is only ever constructed with a
// results-app token.
package ghwrite

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"
)

// Client is a Git Data API client bound to one token.
type Client struct {
	Base  string // API root, no trailing slash
	Token string
	HTTP  *http.Client
}

func (c *Client) httpClient() *http.Client {
	if c.HTTP != nil {
		return c.HTTP
	}
	return &http.Client{Timeout: 30 * time.Second}
}

// do performs one JSON call. A non-2xx status is an error that
// carries the status and GitHub's message, never the token.
func (c *Client) do(ctx context.Context, method, path string, in any, out any) (int, error) {
	var body io.Reader
	if in != nil {
		raw, err := json.Marshal(in)
		if err != nil {
			return 0, err
		}
		body = bytes.NewReader(raw)
	}
	req, err := http.NewRequestWithContext(ctx, method, c.Base+path, body)
	if err != nil {
		return 0, err
	}
	req.Header.Set("Authorization", "Bearer "+c.Token)
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("User-Agent", "cortex-critic-workbench/1")
	req.Header.Set("X-GitHub-Api-Version", "2022-11-28")
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return 0, fmt.Errorf("ghwrite: %s %s: %w", method, path, err)
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 4<<20))
	if err != nil {
		return resp.StatusCode, err
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		var e struct {
			Message string `json:"message"`
		}
		_ = json.Unmarshal(raw, &e)
		return resp.StatusCode, fmt.Errorf("ghwrite: %s %s: status %d: %s", method, path, resp.StatusCode, e.Message)
	}
	if out != nil {
		if err := json.Unmarshal(raw, out); err != nil {
			return resp.StatusCode, fmt.Errorf("ghwrite: %s %s: unreadable response", method, path)
		}
	}
	return resp.StatusCode, nil
}

// DefaultBranch returns the repo's default branch name.
func (c *Client) DefaultBranch(ctx context.Context, repo string) (string, error) {
	var out struct {
		DefaultBranch string `json:"default_branch"`
	}
	if _, err := c.do(ctx, http.MethodGet, "/repos/"+repo, nil, &out); err != nil {
		return "", err
	}
	if out.DefaultBranch == "" {
		return "main", nil
	}
	return out.DefaultBranch, nil
}

// RefHead returns the commit sha at the head of branch. An
// empty repo (the ref does not exist yet) reports empty=true
// with no error: the first filing creates the ref instead of
// updating it.
func (c *Client) RefHead(ctx context.Context, repo, branch string) (sha string, empty bool, err error) {
	var out struct {
		Object struct {
			SHA string `json:"sha"`
		} `json:"object"`
	}
	status, err := c.do(ctx, http.MethodGet, "/repos/"+repo+"/git/ref/heads/"+branch, nil, &out)
	if err != nil {
		if status == http.StatusNotFound {
			return "", true, nil
		}
		return "", false, err
	}
	return out.Object.SHA, false, nil
}

// CommitTree returns the tree sha of one commit.
func (c *Client) CommitTree(ctx context.Context, repo, commitSHA string) (string, error) {
	var out struct {
		Tree struct {
			SHA string `json:"sha"`
		} `json:"tree"`
	}
	if _, err := c.do(ctx, http.MethodGet, "/repos/"+repo+"/git/commits/"+commitSHA, nil, &out); err != nil {
		return "", err
	}
	return out.Tree.SHA, nil
}

// FileText returns the decoded text of one file on the
// default branch. found=false covers a missing file and an
// empty repo alike.
func (c *Client) FileText(ctx context.Context, repo, path string) (text string, found bool, err error) {
	var out struct {
		Content string `json:"content"`
	}
	status, err := c.do(ctx, http.MethodGet, "/repos/"+repo+"/contents/"+path, nil, &out)
	if err != nil {
		if status == http.StatusNotFound {
			return "", false, nil
		}
		return "", false, err
	}
	raw, derr := base64.StdEncoding.DecodeString(strings.ReplaceAll(out.Content, "\n", ""))
	if derr != nil {
		return "", false, fmt.Errorf("ghwrite: decoding %s: %w", path, derr)
	}
	return string(raw), true, nil
}

// CreateBlob stores one file's content and returns its sha.
func (c *Client) CreateBlob(ctx context.Context, repo, content string) (string, error) {
	var out struct {
		SHA string `json:"sha"`
	}
	_, err := c.do(ctx, http.MethodPost, "/repos/"+repo+"/git/blobs", map[string]string{
		"content":  base64.StdEncoding.EncodeToString([]byte(content)),
		"encoding": "base64",
	}, &out)
	if err != nil {
		return "", err
	}
	return out.SHA, nil
}

// TreeEntry is one file placed by a tree.
type TreeEntry struct {
	Path string `json:"path"`
	Mode string `json:"mode"`
	Type string `json:"type"`
	SHA  string `json:"sha"`
}

// CreateTree builds a tree on top of baseTree (empty string
// for a repo with no commits yet) and returns its sha.
func (c *Client) CreateTree(ctx context.Context, repo, baseTree string, entries []TreeEntry) (string, error) {
	in := map[string]any{"tree": entries}
	if baseTree != "" {
		in["base_tree"] = baseTree
	}
	var out struct {
		SHA string `json:"sha"`
	}
	_, err := c.do(ctx, http.MethodPost, "/repos/"+repo+"/git/trees", in, &out)
	if err != nil {
		return "", err
	}
	return out.SHA, nil
}

// CreateCommit creates a commit over tree with the given
// parents (none for a repo's first commit).
func (c *Client) CreateCommit(ctx context.Context, repo, message, tree string, parents []string) (string, error) {
	if parents == nil {
		parents = []string{}
	}
	var out struct {
		SHA string `json:"sha"`
	}
	_, err := c.do(ctx, http.MethodPost, "/repos/"+repo+"/git/commits", map[string]any{
		"message": message, "tree": tree, "parents": parents,
	}, &out)
	if err != nil {
		return "", err
	}
	return out.SHA, nil
}

// UpdateRef moves an existing branch to a new commit.
func (c *Client) UpdateRef(ctx context.Context, repo, branch, sha string) error {
	_, err := c.do(ctx, http.MethodPatch, "/repos/"+repo+"/git/refs/heads/"+branch, map[string]string{"sha": sha}, nil)
	return err
}

// CreateRef creates a branch ref, for a repo's first commit.
func (c *Client) CreateRef(ctx context.Context, repo, branch, sha string) error {
	_, err := c.do(ctx, http.MethodPost, "/repos/"+repo+"/git/refs", map[string]string{
		"ref": "refs/heads/" + branch, "sha": sha,
	}, nil)
	return err
}
